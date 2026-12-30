import { AppWindow, Maximize2, Minus, Square } from "lucide-react";
import type { PageProps } from "../ui/contracts";
import type { WindowConfig } from "../types/config";
import { AdvancedGroup, Choice, Group, Numeric, PageHeading, Row, Toggle } from "./setting-fields";

export function WindowPage({config,patch,t,runtime,busy,invalid}:PageProps) {
  const w=config.merged.window;
  const platform=runtime?.platform.toLowerCase()??"";
  const mac=platform.includes("mac")||platform.includes("darwin");
  const wayland=platform.includes("wayland");
  const blur=mac||wayland;
  const restart=t("Applied to new terminal windows","在新终端窗口生效");
  const unavailable=t("Unavailable on this platform; existing value retained.","此平台不支持；保留现有值。");
  const set=<K extends keyof WindowConfig>(key:K,value:WindowConfig[K])=>patch(c=>{c.window[key]=value;});
  const decorationOptions=[
    {value:"Full" as const,label:t("Full","完整"),Icon:AppWindow},
    {value:"Transparent" as const,label:t("Transparent","透明"),Icon:Minus,disabled:!mac},
    {value:"Buttonless" as const,label:t("Buttonless","无按钮"),Icon:Square,disabled:!mac},
    {value:"None" as const,label:t("None","无装饰"),Icon:Maximize2}
  ];
  return <><PageHeading title={t("Window","窗口")}/>
    <Group title={t("Appearance","外观")}>
      <Row title={t("Decorations","窗口装饰")} hint={!mac?t("Transparent and Buttonless require macOS.","透明和无按钮装饰仅支持 macOS。"):undefined}>
        <div className="settings-decoration-grid" role="group" aria-label={t("Decorations","窗口装饰")}>{decorationOptions.map(({value,label,Icon,disabled})=>
          <button key={value} type="button" className={"settings-decoration"+(w.decorations===value?" is-selected":"")}
            aria-pressed={w.decorations===value} disabled={busy||disabled} onClick={()=>set("decorations",value)}><Icon size={22} aria-hidden="true"/><span>{label}</span></button>)}</div>
      </Row>
      <Row title={t("Opacity","透明度")}><Numeric field="window.opacity" label={t("Opacity","透明度")} value={Number((w.opacity*100).toFixed(5))}
        onChange={v=>set("opacity",v/100)} invalid={invalid} t={t} rule={{min:0,max:100}} slider={{min:0,max:100,step:1}} unit="%" disabled={busy}/></Row>
      <Row title={t("Horizontal padding","水平内边距")}><Numeric field="window.padding.x" label={t("Horizontal padding","水平内边距")} value={w.padding.x}
        onChange={v=>patch(c=>{c.window.padding.x=v})} invalid={invalid} t={t} rule={{min:0,max:65535,integer:true}} slider={{min:0,max:40,step:1}} unit="px" disabled={busy}/></Row>
      <Row title={t("Vertical padding","垂直内边距")}><Numeric field="window.padding.y" label={t("Vertical padding","垂直内边距")} value={w.padding.y}
        onChange={v=>patch(c=>{c.window.padding.y=v})} invalid={invalid} t={t} rule={{min:0,max:65535,integer:true}} slider={{min:0,max:40,step:1}} unit="px" disabled={busy}/></Row>
      <Row title={t("Dynamic padding","动态内边距")}><Toggle label={t("Dynamic padding","动态内边距")} value={w.dynamic_padding} disabled={busy} onChange={v=>set("dynamic_padding",v)}/></Row>
      <Row title={t("Blur behind window","背景模糊")} hint={blur?t("Compositor support required","需要窗口管理器支持"):unavailable}><Toggle label={t("Blur behind window","背景模糊")} value={w.blur} disabled={busy||!blur} onChange={v=>set("blur",v)}/></Row>
    </Group>
    <Group title={t("Behavior","行为")}>
      <Row title={t("Dynamic title","动态标题")}><Toggle label={t("Dynamic title","动态标题")} value={w.dynamic_title} disabled={busy} onChange={v=>set("dynamic_title",v)}/></Row>
      <Row title={t("Option as Alt","将 Option 视为 Alt")} hint={!mac?unavailable:undefined}>
        <Choice label={t("Option as Alt","将 Option 视为 Alt")} value={w.option_as_alt} onChange={v=>set("option_as_alt",v)} disabled={busy||!mac} options={[
          {value:"None",label:t("None","无")},{value:"OnlyLeft",label:t("Left only","仅左侧")},{value:"OnlyRight",label:t("Right only","仅右侧")},{value:"Both",label:t("Both","两侧")}]} />
      </Row>
    </Group>
    <AdvancedGroup title={t("Advanced window settings","高级窗口设置")}>
      <Row title={t("Startup columns","启动列数")} hint={restart+" · "+t("0 = automatic","0 = 自动")}><Numeric field="window.dimensions.columns" label={t("Startup columns","启动列数")} value={w.dimensions.columns}
        onChange={v=>patch(c=>{c.window.dimensions.columns=v})} invalid={invalid} t={t} rule={{min:0,max:4294967295,integer:true,forbidden:[1]}} unit={t("cols","列")} disabled={busy}/></Row>
      <Row title={t("Startup lines","启动行数")} hint={restart+" · "+t("0 = automatic","0 = 自动")}><Numeric field="window.dimensions.lines" label={t("Startup lines","启动行数")} value={w.dimensions.lines}
        onChange={v=>patch(c=>{c.window.dimensions.lines=v})} invalid={invalid} t={t} rule={{min:0,max:4294967295,integer:true}} unit={t("rows","行")} disabled={busy}/></Row>
      <Row title={t("Startup mode","启动模式")} hint={restart+(!mac?" · "+t("Simple fullscreen is macOS only.","独立全屏仅支持 macOS。"):"")}>
        <Choice label={t("Startup mode","启动模式")} value={w.startup_mode} onChange={v=>set("startup_mode",v)} disabled={busy} options={[
          {value:"Windowed",label:t("Windowed","普通窗口")},{value:"Maximized",label:t("Maximized","最大化")},{value:"Fullscreen",label:t("Fullscreen","全屏")},{value:"SimpleFullscreen",label:t("Simple fullscreen (macOS)","独立全屏 (macOS)"),disabled:!mac}]} />
      </Row>
      <Row title={t("Window level","窗口层级")} hint={!runtime?.version?t("Alacritty version unknown; existing value retained.","Alacritty 版本未知；保留现有值。"):t("Requires window manager support","需要窗口管理器支持")}>
        <Choice label={t("Window level","窗口层级")} value={w.level} onChange={v=>set("level",v)} disabled={busy||!runtime?.version||wayland} options={[{value:"Normal",label:t("Normal","普通")},{value:"AlwaysOnTop",label:t("Always on top","始终置顶")}]} />
      </Row>
      <Row title={t("Resize by character cells","按字符格缩放")} hint={!runtime?.resizeIncrements?unavailable:t("Supported by the current version and platform","当前版本及平台支持")}><Toggle label={t("Resize by character cells","按字符格缩放")} value={w.resize_increments} disabled={busy||!runtime?.resizeIncrements} onChange={v=>set("resize_increments",v)}/></Row>
      <Row title={t("Window title","窗口标题")} hint={restart}><input type="text" aria-label={t("Window title","窗口标题")} value={w.title} disabled={busy} onChange={e=>set("title",e.target.value)} /></Row>
    </AdvancedGroup>
  </>;
}
