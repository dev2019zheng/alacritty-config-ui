export interface NumberRule {
  min:number;
  max:number;
  integer?:boolean;
  forbidden?:number[];
}
export function parseNumber(raw:string,rule:NumberRule): number | null {
  if(!raw.trim() || !/^[+-]?(?:\d+\.?\d*|\.\d+)$/.test(raw.trim())) return null;
  const value=Number(raw);
  return Number.isFinite(value) && (!rule.integer||Number.isInteger(value)) && value>=rule.min && value<=rule.max && !rule.forbidden?.includes(value) ? value : null;
}

type FaceKey="normal"|"bold"|"italic"|"bold_italic";
export function chooseStyle(styles:string[],current:string,face:FaceKey):string {
  if(styles.includes(current))return current;
  if(!styles.length)return current;
  const words=face.replace("bold_italic","bold italic").split(" ");
  const preferred=styles.find(style=>{
    const lower=style.toLowerCase();
    const bold=/bold|heavy|black/.test(lower), italic=/italic|oblique/.test(lower);
    return bold===words.includes("bold")&&italic===words.includes("italic");
  });
  return preferred??styles[0];
}
