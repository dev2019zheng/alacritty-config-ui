export interface FieldComparison {
  path:string;
  draft:unknown;
  runtime:unknown;
  status:"match"|"different"|"missing";
}
const normalize=(input:unknown):unknown=>{
  if(typeof input==="string"&&/^(#|0x)[0-9a-f]{6}$/i.test(input))return `#${input.replace(/^(#|0x)/i,"").toLowerCase()}`;
  if(Array.isArray(input))return input.map(normalize);
  if(input&&typeof input==="object")return Object.fromEntries(Object.entries(input as Record<string,unknown>).sort(([a],[b])=>a.localeCompare(b)).map(([k,v])=>[k,normalize(v)]));
  return input;
};
const equal=(a:unknown,b:unknown)=>JSON.stringify(normalize(a))===JSON.stringify(normalize(b));
export function compareRuntimeSection(draft:unknown,runtime:unknown,path:string):FieldComparison[] {
  if(draft&&typeof draft==="object"&&!Array.isArray(draft)){
    // A missing section is not a default, nor equivalent to null or an empty object.
    return Object.entries(draft as Record<string,unknown>).flatMap(([name,value])=>
      compareRuntimeSection(value,runtime&&typeof runtime==="object"?(runtime as Record<string,unknown>)[name]:undefined,path+"."+name));
  }
  return [{path,draft,runtime,status:runtime===undefined?"missing":equal(draft,runtime)?"match":"different"}];
}
