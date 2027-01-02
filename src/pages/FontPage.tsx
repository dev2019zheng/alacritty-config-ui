import type { FontFace } from "../types/config";
import type { FontFamilyInfo, PageProps, Translate } from "../ui/contracts";
import { chooseStyle } from "./settings-rules";
import { AdvancedGroup, Group, Numeric, PageHeading, Row, Toggle } from "./setting-fields";

const faceKeys=["normal","bold","italic","bold_italic"] as const;
type FaceKey=typeof faceKeys[number];
const faceLabels = (t:Translate):Record<FaceKey,string>=>({
  normal:t("Regular","常规"),bold:t("Bold","粗体"),italic:t("Italic","斜体"),bold_italic:t("Bold italic","粗斜体")
});
function changeFamily(families:FontFamilyInfo[],face:FontFace,family:string,kind:FaceKey):FontFace {
  const styles=families.find(f=>f.family===family)?.styles??[];
  return {family,style:chooseStyle(styles,face.style,kind)};
}
export function FontPage({config,fonts,patch,t,busy:pageBusy,invalid,autoDraftDirty,fontDoctor}:PageProps) {
  const busy=pageBusy||config.readOnly||!!autoDraftDirty;
  const font=config.merged.font, labels=faceLabels(t);
  const families=fonts.filter(f=>f.family.trim()).slice().sort((a,b)=>a.family.localeCompare(b.family));
  const fontFamily=(family:string)=>families.find(f=>f.family===family);
  const allFamily=faceKeys.every(k=>font[k].family===font.normal.family)?font.normal.family:"";
  const familyOptions=(current:string)=><>{!fontFamily(current)&&current&&<option value={current} disabled>{current} · {t("Not found","未找到")}</option>}{families.map(f=><option key={f.family} value={f.family}>{f.family}</option>)}</>;
  return <><PageHeading title={t("Font","字体")}/>
    <Group title={t("Typography","排版")}>
      <Row title={t("Font size","字号")}><Numeric field="font.size" label={t("Font size","字号")} value={font.size} onChange={v=>patch(c=>{c.font.size=v})} invalid={invalid} t={t} rule={{min:0.5,max:65535}} slider={{min:8,max:36,step:0.5}} unit="pt" disabled={busy}/></Row>
      <Row title={t("All font families","全部字体族")} hint={t("Set all four faces together","一次设置全部四种字形")}>
        <select aria-label={t("All font families","全部字体族")} value={allFamily} disabled={busy||!families.length} onChange={e=>{const family=e.target.value;patch(c=>{for(const key of faceKeys)c.font[key]=changeFamily(families,c.font[key],family,key);});}}>
          {!allFamily&&<option value="" disabled>{t("Mixed families","不同字体族")}</option>}{familyOptions(allFamily)}
        </select>
      </Row>
    </Group>
    <Group title={t("Font faces","字体字形")}>
      {!families.length&&<p className="notice" role="status">{t("Installed fonts could not be listed. Existing values are retained.","未能列出系统字体，已有值将保留。")}</p>}
      <div className="fonttable settings-font-table">
        <span className="muted settings-font-heading">{t("Face","字形")}</span><span className="muted settings-font-heading">{t("Family","字体族")}</span><span className="muted settings-font-heading">{t("Style","样式")}</span>
        {faceKeys.map(key=>{
          const face=font[key], found=fontFamily(face.family), styles=found?.styles??[];
          const missingFamily=!found,missingStyle=!!found&&!styles.includes(face.style);
          return <div className="settings-font-row" key={key}>
            <strong>{labels[key]}</strong>
            <div><select aria-label={labels[key]+" "+t("family","字体族")} value={face.family} disabled={busy||!families.length}
              onChange={e=>{const family=e.target.value;patch(c=>{c.font[key]=changeFamily(families,c.font[key],family,key)})}}>
              {familyOptions(face.family)}</select>
            {missingFamily&&<small className="compat-message">{t("Family not found; retained.","字体族未找到；已保留。")}</small>}</div>
            <div><select aria-label={labels[key]+" "+t("style","字形样式")} value={face.style} disabled={busy||!styles.length}
              onChange={e=>{const style=e.target.value;patch(c=>{c.font[key].style=style})}}>
              {!styles.includes(face.style)&&<option value={face.style} disabled>{face.style||t("Default","默认")} · {t("Not found","未找到")}</option>}
              {styles.map(s=><option key={s} value={s}>{s}</option>)}</select>
            {missingStyle&&<small className="compat-message">{t("Style not found; retained.","样式未找到；已保留。")}</small>}</div>
          </div>;
        })}
      </div>
    </Group>
    {fontDoctor}
    <Group title={t("Rendering","渲染")}>
      <Row title={t("Built-in box drawing","内建线框绘制")}><Toggle label={t("Built-in box drawing","内建线框绘制")} value={font.builtin_box_drawing} disabled={busy} onChange={v=>patch(c=>{c.font.builtin_box_drawing=v})}/></Row>
    </Group>
    <AdvancedGroup title={t("Advanced typography","高级排版")}>
      {([
        ["offset","x",t("Letter spacing","字距"),undefined],
        ["offset","y",t("Line spacing","行距"),undefined],
        ["glyph_offset","x",t("Glyph horizontal offset","字形水平偏移"),undefined],
        ["glyph_offset","y",t("Glyph vertical offset","字形垂直偏移"),t("Positive moves the glyph upward","正值向上偏移")]
      ] as const).map(([group,axis,label,hint])=>
        <Row key={group+"."+axis} title={label} hint={hint}><Numeric field={"font."+group+"."+axis} label={label} value={font[group][axis]} onChange={v=>patch(c=>{c.font[group][axis]=v})} invalid={invalid} t={t} rule={{min:-128,max:127,integer:true}} slider={{min:-8,max:20,step:1}} unit="px" disabled={busy}/></Row>
      )}
    </AdvancedGroup>
  </>;
}
