import type { PageProps } from "../ui/contracts";
import type { CursorBlinking, CursorShape } from "../types/config";
import { AdvancedGroup, Choice, Group, Numeric, PageHeading, Row, Toggle } from "./setting-fields";
import { BindingEditor } from "./BindingEditor";

export function TerminalPage(props:PageProps) {
  const {config,patch,t,busy,invalid}=props;
  const {cursor,selection,scrolling,mouse}=config.merged;
  const shapes: {value:CursorShape;label:string}[]=[
    {value:"Block",label:t("Block","方块")},{value:"Underline",label:t("Underline","下划线")},{value:"Beam",label:t("Beam","竖线")}
  ];
  const blinks:{value:CursorBlinking;label:string}[]=[
    {value:"Never",label:t("Never","从不")},{value:"Off",label:t("Off","关闭")},{value:"On",label:t("On","开启")},{value:"Always",label:t("Always","始终")}
  ];
  const vi=cursor.vi_mode_style==="None"||!cursor.vi_mode_style?null:cursor.vi_mode_style;
  return <><PageHeading title={t("Terminal","终端")}/>
    <Group title={t("Cursor","光标")}>
      <Row title={t("Shape","形状")}><Choice value={cursor.style.shape} label={t("Cursor shape","光标形状")} options={shapes} disabled={busy} onChange={v=>patch(c=>{c.cursor.style.shape=v})}/></Row>
      <Row title={t("Blinking","闪烁")}><Choice value={cursor.style.blinking} label={t("Cursor blinking","光标闪烁")} options={blinks} disabled={busy} onChange={v=>patch(c=>{c.cursor.style.blinking=v})}/></Row>
      <Row title={t("Hollow when unfocused","失焦时空心")}><Toggle label={t("Hollow when unfocused","失焦时空心")} value={cursor.unfocused_hollow} disabled={busy} onChange={v=>patch(c=>{c.cursor.unfocused_hollow=v})}/></Row>
      <Row title={t("Thickness","厚度")}><Numeric field="cursor.thickness" value={Number(cursor.thickness.toFixed(6))} label={t("Cursor thickness","光标厚度")} onChange={v=>patch(c=>{c.cursor.thickness=v})} invalid={invalid} t={t} rule={{min:0,max:1}} slider={{min:0,max:1,step:0.01}} disabled={busy}/></Row>
      <Row title={t("Vi mode cursor","Vi 模式光标")}>
        <Choice value={vi?"Independent":"Follow"} label={t("Vi mode cursor","Vi 模式光标")} disabled={busy} options={[
          {value:"Follow",label:t("Follow cursor","跟随主光标")},{value:"Independent",label:t("Independent","独立")}]} onChange={v=>patch(c=>{c.cursor.vi_mode_style=v==="Follow"?"None":{...c.cursor.style}})}/>
      </Row>
      {vi&&<>
        <Row title={t("Vi cursor shape","Vi 光标形状")}><Choice value={vi.shape} label={t("Vi cursor shape","Vi 光标形状")} options={shapes} disabled={busy} onChange={v=>patch(c=>{if(c.cursor.vi_mode_style!=="None"&&c.cursor.vi_mode_style)c.cursor.vi_mode_style.shape=v})}/></Row>
        <Row title={t("Vi cursor blinking","Vi 光标闪烁")}><Choice value={vi.blinking} label={t("Vi cursor blinking","Vi 光标闪烁")} options={blinks} disabled={busy} onChange={v=>patch(c=>{if(c.cursor.vi_mode_style!=="None"&&c.cursor.vi_mode_style)c.cursor.vi_mode_style.blinking=v})}/></Row>
      </>}
    </Group>
    <Group title={t("Selection","选区")}>
      <Row title={t("Semantic escape characters","语义分隔符")}><textarea rows={2} aria-label={t("Semantic escape characters","语义分隔符")} value={selection.semantic_escape_chars} disabled={busy} onChange={e=>{const v=e.target.value;patch(c=>{c.selection.semantic_escape_chars=v})}}/></Row>
      <Row title={t("Copy selection to clipboard","选中时复制到剪贴板")}><Toggle label={t("Copy selection to clipboard","选中时复制到剪贴板")} value={selection.save_to_clipboard} disabled={busy} onChange={v=>patch(c=>{c.selection.save_to_clipboard=v})}/></Row>
    </Group>
    <Group title={t("Scrolling","滚动")}>
      <Row title={t("History","历史行数")} hint={t("0 = disabled","0 = 禁用")}><Numeric field="scrolling.history" label={t("History","历史行数")} value={scrolling.history} onChange={v=>patch(c=>{c.scrolling.history=v})} invalid={invalid} t={t} rule={{min:0,max:100000,integer:true}} slider={{min:0,max:100000,step:1000}} unit={t("lines","行")} disabled={busy}/></Row>
      <Row title={t("Scroll multiplier","滚动倍率")}><Numeric field="scrolling.multiplier" label={t("Scroll multiplier","滚动倍率")} value={scrolling.multiplier} onChange={v=>patch(c=>{c.scrolling.multiplier=v})} invalid={invalid} t={t} rule={{min:0,max:255,integer:true}} slider={{min:1,max:20,step:1}} unit="×" disabled={busy}/></Row>
    </Group>
    <AdvancedGroup title={t("Advanced terminal settings","高级终端设置")}>
      <Row title={t("Blink interval","闪烁间隔")} hint={t("Effective minimum: 10 ms","实际最短间隔：10 ms")}><Numeric field="cursor.blink_interval" label={t("Blink interval","闪烁间隔")} value={cursor.blink_interval} onChange={v=>patch(c=>{c.cursor.blink_interval=v})} invalid={invalid} t={t} rule={{min:0,max:Number.MAX_SAFE_INTEGER,integer:true}} unit="ms" disabled={busy}/></Row>
      <Row title={t("Blink timeout","闪烁超时")} hint={t("0 = no timeout","0 = 无超时")}><Numeric field="cursor.blink_timeout" label={t("Blink timeout","闪烁超时")} value={cursor.blink_timeout} onChange={v=>patch(c=>{c.cursor.blink_timeout=v})} invalid={invalid} t={t} rule={{min:0,max:255,integer:true}} unit="s" disabled={busy}/></Row>
      <Row title={t("Hide mouse while typing","输入时隐藏鼠标")}><Toggle label={t("Hide mouse while typing","输入时隐藏鼠标")} value={mouse.hide_when_typing} disabled={busy} onChange={v=>patch(c=>{c.mouse.hide_when_typing=v})}/></Row>
    </AdvancedGroup>
    <AdvancedGroup title={t("Keyboard and mouse bindings","键盘和鼠标绑定")}><BindingEditor {...props}/></AdvancedGroup>
  </>;
}
