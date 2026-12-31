// Static output, sorted by asset name. Keep the original line endings inside each literal.
pub const STYLES: [(&str, &str); 8] = [
    ("connections.css", r###"#page:has(#connections){display:flex;flex-direction:column;overflow:hidden;padding:0;border:none;background:var(--background)}
#page:has(#connections) h1{display:none}
#connections{display:flex;flex-direction:column;min-height:0;flex:1;container-type:inline-size;font-size:14px;--muted:light-dark(color-mix(in oklab,var(--text) 62%,transparent),color-mix(in oklab,var(--text) 60%,transparent));--num:light-dark(color-mix(in oklab,var(--text) 64%,transparent),var(--muted));--soft:light-dark(var(--muted),color-mix(in oklab,var(--text) 50%,transparent))}
#connections :is(button,select,input,textarea){font:inherit;color:inherit;background:var(--panel);border:1px solid var(--edge);border-radius:16px;padding:4px 10px;min-width:0;height:32px}
#connections :is(input[type=checkbox],input[type=radio]){height:16px;width:16px}
#connections textarea{height:76px;border-radius:8px}
#connections button{cursor:pointer;white-space:nowrap}
#connections button:hover{background:var(--selection)}
#connections button:disabled{opacity:.4;cursor:default}
#connections svg{display:block;width:16px;height:16px;pointer-events:none}
.cn-tools,.cn-actions,.cn-tabs{display:flex;align-items:center;gap:6px}
.cn-tools{padding:8px;flex-wrap:wrap;gap:8px}
#connections .cn-tabs{gap:0}
#connections .cn-actions button{padding:7px;width:32px}
#cn-search-box{flex:1;max-width:320px}
.cn-actions{margin-left:auto}
#cn-scroll{overflow:auto;min-height:0;flex:1;margin:4px 12px calc(12px + var(--dock));border-radius:16px;background:var(--panel);overflow-anchor:none}
@container(max-width:720px){.cn-tabs{order:-2}.cn-actions{order:-1}#connections #cn-search-box{flex-basis:100%;max-width:none}}
#connections .cn-tools{background:color-mix(in srgb,var(--panel) 50%,transparent);box-shadow:0 1px 2px var(--edge);gap:8px}
#connections .cn-tools :is(input,select,button){border-radius:10px;font-weight:500}
#connections .cn-actions{gap:8px}
#connections .cn-actions button,#connections [data-op=close]{border-radius:50%;background:var(--background);border:0;padding:8px}
#connections .cn-tabs{background:var(--selection);border-radius:10px;padding:3px}
#connections .cn-tabs button{height:26px;border:0;padding:2px 10px;display:inline-flex;align-items:center;justify-content:center;gap:6px;background:transparent;position:relative}
#connections .cn-tabs button[aria-pressed=false]{background:transparent;opacity:.6}
#connections [data-op=close]{width:24px;height:24px;padding:4px}
#cn-scroll{margin-top:12px;border-radius:12px}
#cn-list table{border-collapse:separate;border-spacing:0;width:100%;white-space:nowrap;font-size:14px}
#cn-list table.manual{table-layout:fixed;width:max-content}
#cn-list :is(th,td){border:none;padding:0 12px;overflow:hidden;text-overflow:ellipsis;box-sizing:border-box}
#cn-list thead{position:sticky;top:0;background:var(--panel);color:color-mix(in oklab,var(--text) 60%,transparent);z-index:3}
#cn-list th{height:40px;font-weight:600;cursor:pointer}
#cn-list th>div{display:flex;align-items:center;gap:4px}
#cn-list td.num-col{text-align:right}
#cn-list th.num-col>div{justify-content:flex-end}
#cn-list tr[data-op]{cursor:pointer}
#cn-list tbody tr[data-stripe]{--row-bg:color-mix(in srgb,var(--text) 3%,var(--panel));background:var(--row-bg)}
#cn-list tbody tr[data-op]:hover{--row-bg:color-mix(in srgb,var(--text) 10%,var(--panel));background:var(--row-bg)}
#cn-list .unit{font-size:12px;line-height:0}
#cn-list :not(.dim)>td :is(.unit,.is-zero){color:var(--num)}
#cn-list tr.dim,#cn-list .dim .cn-line{opacity:.6}
#cn-list .cn-group{font-weight:500}
#cn-list mark{color:#000;background:#ffdf20;border-radius:2px}
.cn-empty{height:360px;display:grid;place-content:center;justify-items:center;color:var(--soft);font-size:16px;gap:12px}
#connections .cn-empty svg{width:40px;height:40px;opacity:.6}
#connections #cn-source-trigger{width:160px;text-align:left;overflow:hidden;text-overflow:ellipsis}
#cn-order{display:flex;min-width:0}
#connections[data-layout=table] #cn-order{display:none}
#connections[data-layout=card] #cn-scroll{background:none;border-radius:0;margin:12px 0 0;padding:0 12px}
#connections[data-layout=card] #cn-list{padding-bottom:calc(100px + var(--dock))}
#connections[data-layout=card] #cn-body{display:flex;flex-direction:column;gap:8px}
#connections[data-layout=card] .cn-row,#connections[data-layout=card] .cn-group{border-radius:12px;background:var(--panel);box-sizing:border-box;padding:8px 12px;box-shadow:0 1px 2px var(--edge);cursor:pointer;overflow:hidden}
#connections[data-layout=card] .cn-group small{color:var(--soft);font-size:12px}
.cn-line{display:flex;align-items:center;gap:4px;height:20px;line-height:20px;color:color-mix(in oklab,var(--text) 65%,transparent)}
.cn-line+.cn-line{margin-top:4px}
.cn-line>div{display:flex;align-items:center;white-space:nowrap;min-width:0}
.cn-line>div:first-child{margin-right:auto;flex:1}
.cn-line .num{overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
.cn-line [data-col=host]{color:var(--text)}
.cn-line :is([data-col=dl],[data-col=ul],[data-col=download],[data-col=upload]){gap:4px;font-size:12px;margin-right:4px;flex-shrink:0}
.cn-line i{font-style:normal;color:var(--color-success,light-dark(#34c759,#30d158));font-size:14px}
.cn-line :is([data-col=upload],[data-col=ul]) i{color:var(--color-info,light-dark(#5ac8fa,#64d2ff))}
#cn-list .cn-line .speed{font-size:13px;line-height:16px}
#cn-list .cn-line .unit{font-size:10px}
#cn-list .cn-row:not(.dim) .cn-line .speed{color:var(--text)}
#cn-list .cn-row:not(.dim) .cn-line :is(.unit,.speed.is-zero){color:var(--muted)}
#cn-list .cn-row:not(.dim) .cn-line .is-zero i{opacity:.45}
@container(max-width:860px){
 #connections[data-layout=card] .cn-tools .cn-tabs{order:-3;margin-right:50%}
 #connections[data-layout=card] #cn-order{order:-2;flex:1}
 #connections[data-layout=card] #cn-order select{flex:1}
 #connections[data-layout=card] .cn-actions{order:-1}
 #connections[data-layout=card] #cn-search-box{flex:1 1 45%;max-width:none}
 #connections[data-layout=card] #cn-source-trigger{width:min(42%,160px)}
}
@container(max-width:720px){
 #connections[data-layout=table] #cn-search-box{flex:1 1 40%}
 #connections[data-layout=table] #cn-source-trigger{width:min(42%,160px)}
}
#connections :is(button,select,input){min-height:0}
#cn-order button{flex:none}
#cn-scroll,#cn-detail .cn-panel{scrollbar-width:thin;scrollbar-color:color-mix(in srgb,var(--text) 35%,transparent) transparent}
#cn-list table:not(.manual) td:is([data-col=host],[data-col=rule],[data-col=chains]){max-width:576px}
#cn-list table:not(.manual) td[data-col=host]{max-width:320px}
#cn-list tr.cn-space{background:transparent;pointer-events:none}
#cn-list .cn-space td{padding:0;border:0;height:0}
@container(max-width:860px){
 #connections[data-layout=card] .cn-tools{display:grid;grid-template-columns:minmax(0,1fr) auto;grid-template-rows:32px 32px 32px}
 #connections[data-layout=card] .cn-tools .cn-tabs{grid-row:1;grid-column:1/-1;margin:0}
 #connections[data-layout=card] #cn-order{grid-row:2;grid-column:1}
 #connections[data-layout=card] .cn-actions{grid-row:2;grid-column:2}
 #connections[data-layout=card] #cn-source-trigger{grid-row:3;grid-column:1;width:100%}
 #connections[data-layout=card] #cn-search-box{grid-row:3;grid-column:2;width:100%}
}
#connections .cn-tabs{justify-self:start}
#connections .cn-tabs button{border-radius:8px}
#cn-list th{position:relative}
#connections #cn-list th button{background:transparent;border:0;color:var(--text);padding:0;width:20px;height:24px;font:16px/1 system-ui}
#connections #cn-list th button:hover{background:var(--selection)}
#cn-list [data-resize]{position:absolute;inset:0 0 0 auto;width:4px;cursor:ew-resize;touch-action:none;background:var(--text);opacity:0}
#cn-list .cn-line [data-col=time]{flex-shrink:0}
#cn-list .cn-line .speed{white-space:nowrap}
#cn-list .cn-line [data-col=close]{flex:none}
#cn-list .cn-line>[data-col]:first-child:last-child{flex:1}
#cn-search-box{position:relative;min-width:0}
#connections #cn-search{width:100%;padding-inline:32px 28px}
#cn-search::-webkit-search-cancel-button,#cn-search::-webkit-calendar-picker-indicator{display:none!important}
#connections #cn-search-box button{position:absolute;top:50%;transform:translateY(-50%);display:grid;place-items:center;border:0;border-radius:50%;padding:0;background:transparent;color:inherit}
#connections #cn-search-box button:hover{background:var(--selection)}
#connections [data-op=scope]{left:4px;width:24px;height:24px}
#connections [data-op=scope] svg{width:14px;height:14px}
#connections [data-op=scope][aria-pressed=false] svg{opacity:.5}
#connections [data-op=scope][aria-pressed=true] svg{color:var(--theme-selected-ink,var(--color-primary));fill:currentColor;fill-opacity:.4}
#connections [data-op=clear]{right:4px;width:20px;height:20px}
#connections [data-op=clear] svg,#connections [data-op=all] svg{width:12px;height:12px}
#connections [data-op=all] svg{opacity:.7}
#connections #cn-list th button{display:grid;place-items:center;flex:none}
#connections .cn-group svg,#connections #cn-detail svg{display:block}
#connections[data-layout=card] .cn-group[aria-expanded=true] svg{transform:rotate(90deg)}
#connections .cn-line i svg{width:14px;height:14px}
#connections .cn-line :is([data-col=dl],[data-col=ul]) i svg{width:12px;height:12px;stroke-width:2}
.cn-separator{display:inline-flex;align-items:center;font-size:0;line-height:0;vertical-align:middle;transform:translateY(-1.3px)}
#connections #cn-order{flex:1 1 184px}
@container(min-width:861px){
 #connections[data-layout=card] #cn-order{flex-basis:0%}
 #connections[data-layout=card] #cn-search-box{max-width:none}
}
#connections #cn-sort-trigger{flex:1;width:auto;border-radius:10px 0 0 10px}
#connections #cn-direction{background:var(--background);width:40px;height:32px;display:grid;place-items:center;border-radius:0 10px 10px 0;margin-left:-1px}
#connections #cn-search{padding-inline-start:28px}
#connections #cn-scope{z-index:2}
#connections [data-op=clear]{z-index:2}
#connections .ui-menu [data-delete]{display:grid;place-items:center;width:20px;height:20px;padding:0;border:none;background:transparent}
#connections .ui-menu [data-delete] svg{width:12px;height:12px}
#connections .ui-menu [data-delete]:hover{background:var(--selection)}
@container(max-width:860px){
 #connections[data-layout=card] #cn-source-trigger{width:min(160px,42cqw);grid-column:1/-1;border-radius:10px 0 0 10px}
 #connections[data-layout=card] #cn-search-box{grid-column:1/-1;margin-left:min(159px,calc(42cqw - 1px));width:auto;justify-self:stretch}
 #connections[data-layout=card] #cn-search{border-radius:0 10px 10px 0}
}
#cn-notice [data-op=dismiss-copy]{background:transparent;border:none;padding:4px;width:24px;height:24px}
#connections .ui-dialog .dialog-head{font-size:16px;min-height:41px}
#connections .ui-dialog [data-close-dialog]{padding:0;background:transparent;color:inherit;border:none;width:24px;height:24px;display:grid;place-items:center}
#cn-settings .dialog-body label>.ui-select{width:48%;min-width:100px}
#cn-settings .dialog-body .ui-input{padding-inline:12px}
#connections #cn-exclude{width:min(189px,55%)}
#connections #cn-help{border:none;background:transparent;padding:0;width:16px;height:16px;opacity:.5}
#connections [data-op=more]{width:100%;min-height:40px;height:40px;justify-content:center;background:var(--background);border:0;border-radius:10px;margin-top:8px;font-weight:600}
#cn-fields strong{font-weight:600}
.cn-columns{display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:12px}
.cn-caption,.cn-presets,.cn-label-edit,.cn-edit-line,.cn-chips{display:flex;align-items:center;gap:8px}
.cn-caption{justify-content:space-between;font-size:12px;color:var(--muted);padding:8px 4px}
.cn-caption small{background:var(--background);border-radius:6px;padding-inline:8px;font-size:12px;color:var(--text)}
.cn-chips{padding:8px;min-height:48px;border-radius:8px;background:var(--background);flex-wrap:wrap;flex:1}
.cn-columns .cn-chips{flex-direction:column;align-items:stretch}
#connections .cn-chips button,#connections .cn-presets button,#connections .cn-edit-line button,#connections [data-op=add-line]{border:0;display:inline-flex;align-items:center;gap:4px;font-weight:600;border-radius:10px;padding:0 12px;min-width:0}
#connections .cn-chips button{box-shadow:0 1px 3px #0001}
.cn-chips span{overflow:hidden;text-overflow:ellipsis}
.cn-chips button>svg{opacity:.4;flex:none}
.cn-chips i{margin-left:auto;opacity:.5}
.cn-chips small{opacity:.4;font-size:12px}
#connections .cn-chips[data-sort-list=available]{background:transparent;border:1px dashed var(--edge)}
#connections .cn-chips[data-sort-list=available] button{box-shadow:none;background:transparent}
#connections .cn-chips[data-sort-list=available] button:hover{background:var(--selection)}
.cn-presets{flex-wrap:wrap;margin-bottom:8px}
.cn-presets strong{margin-right:auto}
#connections .cn-presets button,#connections [data-op=add-line]{background:var(--background)}
#connections [data-op=add-line]{width:100%;margin-top:4px}
.cn-edit-line{padding:8px;border-radius:8px;background:var(--background)}
.cn-edit-line+.cn-edit-line{margin-top:8px}
.cn-edit-line:nth-child(odd){background:var(--selection)}
#connections .cn-edit-line .cn-chips{padding:0;background:transparent;min-height:32px}
#connections .cn-edit-line [data-op=remove-line]{border-radius:50%;width:32px;height:32px;padding:0;justify-content:center;flex:none}

@media(max-width:767px){#connections #cn-exclude{width:128px}}
@media(min-width:768px){#cn-settings .ui-dialog{max-height:90dvh}}

#cn-detail .ui-dialog{width:min(640px,100%);max-height:85dvh}
#cn-detail .dialog-head{gap:8px;font-size:16px}
#cn-detail .dialog-head strong{margin-right:auto}
#cn-detail [data-op=labels]{display:flex;align-items:center;gap:4px;font-size:12px;padding:0 6px;height:24px;background:transparent;border:0}
.cn-details{height:70dvh;display:flex;flex-direction:column;min-height:0}
#cn-detail .cn-tabs{margin:8px 8px 0}
@media(max-width:768px){#cn-detail .cn-tabs{margin:8px}}
#cn-detail [role=tab]{flex:1}
#cn-detail .cn-tabs button[aria-selected=true]{background:var(--color-primary);color:var(--color-primary-content,var(--panel))}
#cn-detail .cn-panel{overflow:auto;flex:1;padding:16px;margin:0;white-space:normal;overflow-wrap:anywhere}
#cn-detail #cn-raw{white-space:pre-wrap;font-size:13px}
#cn-detail section,#cn-geo{background:color-mix(in srgb,var(--background) 40%,var(--panel));padding:12px;border:1px solid var(--edge);border-radius:8px;margin-bottom:12px}
#cn-detail h3{color:var(--theme-selected-ink,var(--color-primary));font:600 14px/20px system-ui;margin:0 0 8px}
#cn-detail dl{display:grid;grid-template-columns:auto minmax(0,1fr);gap:4px 16px;margin:0;line-height:20px}
#cn-detail dt{color:var(--muted)}
#cn-detail dd{margin:0;word-break:break-all}
#cn-geo>div{display:flex;align-items:center;gap:4px;flex-wrap:wrap}
#cn-geo>div+div{margin-top:4px}
#cn-notice button{margin-left:8px;color:inherit;border-color:currentColor}

#connections .cn-tools .cn-tabs{position:relative;isolation:isolate}
.cn-tools .cn-tabs::before{content:"";position:absolute;inset:3px auto 3px 0;transform:translateX(var(--tab-left));width:var(--tab-width);background:var(--color-primary);border-radius:8px;z-index:-1}
#connections .cn-tabs button[aria-pressed=true]{color:var(--color-primary-content,var(--panel))}
.cn-tabs button span{opacity:.7}
#connections [data-op=close]{color:var(--text)}
#cn-list th:hover [data-resize],#cn-list [data-resize]:active{opacity:.6}
#cn-list tr.cn-group td>div{display:flex;align-items:center;gap:4px}
#connections[data-layout=card] .cn-group{display:flex;align-items:center;gap:8px;color:var(--text)}
.cn-group>div{min-width:0;flex:1}
.cn-group>div>div{overflow:hidden;white-space:nowrap;text-overflow:ellipsis;line-height:20px}
.cn-group>div small{display:block;line-height:16px}
.cn-group>span{background:var(--background);border-radius:8px;padding:0 9px;font-size:12px;line-height:20px}
#connections[data-layout=card] .cn-empty{display:block;height:auto;background:var(--panel);border-radius:12px;padding:12px;font-size:14px;color:var(--text)}
@media(prefers-reduced-motion:no-preference){
 .cn-tools .cn-tabs::before{transition:transform .24s,width .24s}
 .cn-group svg{transition:transform 150ms}
}
@media(hover:hover){
 #connections :is(.cn-actions button,[data-op=close],#cn-search-box button,#cn-list th button):enabled:hover{background:var(--theme-hover,light-dark(#dfdfe0,#000))}
}
#connections :is(.cn-actions button,[data-op=close],#cn-search-box button,#cn-list th button):enabled:active{background:var(--theme-press,light-dark(#e5e5e7,#000));translate:0 .5px}
@media(max-width:768px){#connections .cn-tools{background:var(--panel)}}
@container(max-width:720px){
 #connections[data-layout=table] #cn-source-trigger{order:1;width:160px;border-radius:10px 0 0 10px}
 #connections[data-layout=table] #cn-search-box{order:2;flex:1 1 calc(100% - 176px);margin-left:-9px}
 #connections[data-layout=table] #cn-search{border-radius:0 10px 10px 0}
}
#connections .ui-dialog:focus{outline:none}
#connections .cn-tabs button[aria-selected=false]{opacity:.6}
#connections .ui-menu [role=option][aria-selected=true]{font-weight:600}
#connections [data-op=toggle-groups] svg{margin:auto}
#connections .cn-chips [data-no-drag] svg{width:14px;height:14px}
#connections .cn-columns .cn-chips{padding-inline:8px}
#connections #cn-notice svg{width:14px;height:14px}
@media(pointer:fine){
 #cn-list table{user-select:none;cursor:pointer}
 #cn-scroll[data-panning],#cn-scroll[data-panning] *{cursor:grabbing}
}
[data-theme=dim] #cn-list :not(.dim)>td .unit{color:color-mix(in oklab,var(--text) 71%,transparent)}
[data-theme=nord] #cn-list :not(.dim)>td .unit{color:color-mix(in oklab,var(--text) 71%,transparent)}
[data-theme=sunset] #cn-list :not(.dim)>td .unit{color:color-mix(in oklab,var(--text) 69%,transparent)}
[data-theme=dark-monet] #cn-list :not(.dim)>td .unit{color:color-mix(in oklab,var(--text) 76%,transparent)}
[data-theme=light-neutral] #cn-list :not(.dim)>td .unit{color:color-mix(in oklab,var(--text) 65%,transparent)}
[data-theme=light-monet] #cn-list :not(.dim)>td .unit{color:color-mix(in oklab,var(--text) 65%,transparent)}
#connections #cn-geo-retry:not([hidden]){display:inline-flex;align-items:center;gap:6px;flex:none;margin-left:auto;border:0;padding:0 12px 0 10px;background:var(--background)}
@container(min-width:721px){#cn-geo-retry:not([hidden])+.cn-actions{margin-left:0}}
@media(hover:hover){#connections #cn-geo-retry:hover{background:var(--theme-hover,light-dark(#dfdfe0,#000))}}
@container(max-width:860px){
 #connections[data-layout=card] #cn-geo-retry{grid-row:1;grid-column:1/-1;justify-self:end}
 #connections[data-layout=table] #cn-geo-retry{width:32px;padding:0 8px}
 #connections[data-layout=table] #cn-geo-retry span{display:none}
}
@container(max-width:374px){
 #connections[data-layout=card] #cn-geo-retry{width:32px;padding:0 8px}
 #connections[data-layout=card] #cn-geo-retry span{display:none}
}
@container(max-width:720px){
 #connections[data-layout=table] #cn-geo-retry{order:3;margin-left:0}
 #connections[data-layout=table]:has(#cn-geo-retry:not([hidden])) #cn-search-box{flex-basis:calc(100% - 216px)}
}

/* Keep the GeoIP error below the wrapped toolbar and sticky table header.
   Other notices keep their stack and take precedence when it grows. */
body:has(#connections) #ui-messages > .failure[data-key=geo] {
  position: absolute;
  inset: max(100%, 152px) 0 auto;
}
"###),

    ("controls.css", r###".ui-select {
  display: block;
  text-align: left;
  padding: 0.35em 1.6em 0.35em 0.65em;
  position: relative;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  width: 100%;
}
.ui-select::after {
  content: '';
  position: absolute;
  right: 0.45em;
  top: 45%;
  transform: translateY(-50%);
}
.ui-menu,
.ui-tip {
  position: fixed;
  inset: auto;
  margin: 0;
  width: max-content;
  border-radius: 8px;
  padding: 4px;
  font-size: 14px;
  line-height: 20px;
  background: var(--panel);
  color: var(--text);
  border: 1px solid color-mix(in srgb, var(--text) 8%, transparent);
  box-shadow:
    0 10px 15px -3px rgb(0 0 0 / 10%),
    0 4px 6px -4px rgb(0 0 0 / 10%);
  overflow: auto;
  overscroll-behavior: contain;
}
.ui-menu strong {
  display: block;
  padding: 8px 8px 4px;
  font-size: 12px;
  line-height: 16px;
  font-weight: 500;
  color: color-mix(in srgb, var(--text) 45%, transparent);
}
.ui-menu [role='option'] {
  display: flex;
  align-items: center;
  gap: 8px;
  border-radius: 6px;
  cursor: pointer;
  padding: 6px 8px;
}
.ui-menu [role='option'] span {
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
  flex: 1;
}
.ui-menu [aria-selected='true'] {
  color: var(--theme-selected-ink,var(--color-primary));
  font-weight: 500;
}
.ui-menu i {
  display: flex;
  pointer-events: none;
}
.ui-menu svg {
  width: 16px;
  height: 16px;
}
.ui-menu [aria-disabled='true'] {
  opacity: 0.5;
  pointer-events: none;
}
.ui-menu [data-active] {
  background: var(--background);
}
.ui-tip {
  overflow: visible;
  overflow-wrap: anywhere;
  white-space: normal;
  background: var(--color-neutral);
  color: var(--color-neutral-content,#f5f5f7);
  padding: 5px 9px;
  border: 0;
  border-radius: 4px;
  line-height: 1.4;
  pointer-events: none;
  box-shadow:
    0 4px 6px -1px rgb(0 0 0 / 10%),
    0 2px 4px -2px rgb(0 0 0 / 10%);
}
.ui-tip[tabindex] {
  overflow: auto;
  pointer-events: auto;
}
.ui-tip[tabindex]::after {
  content: none;
}
.ui-tip::after {
  content: '';
  position: absolute;
  width: 8px;
  height: 8px;
  rotate: 45deg;
  background: inherit;
  left: calc(var(--tip-x) - 4px);
  bottom: -4px;
}
.ui-tip[data-side='below']::after {
  top: -4px;
}
.ui-tip[data-side='right']::after {
  left: -4px;
  top: calc(var(--tip-y) - 4px);
}
@media (prefers-reduced-motion: no-preference) {
  .ui-menu {
    transition:
      opacity 120ms,
      translate 120ms,
      display 120ms allow-discrete,
      overlay 120ms allow-discrete;
  }
  .ui-menu:not(:popover-open) {
    opacity: 0;
    translate: 0 -4px;
  }
  @starting-style {
    .ui-menu:popover-open {
      opacity: 0;
      translate: 0 -4px;
    }
  }
}
@media (prefers-reduced-motion: no-preference) {
  dialog[open] {
    transition: translate 120ms ease-out;
  }
}
@media (max-width: 768px) {
  .ui-dialog .dialog-head {
    flex-shrink: 0;
  }
}

.ui-dialog [data-close-dialog] svg {
  width: 16px;
  height: 16px;
}

.ui-dialog {
  padding: 0;
  border: 0;
  background: var(--panel);
  color: var(--text);
  border-radius: 12px;
  width: 512px;
  max-width: 100%;
  max-height: calc(100dvh - 32px);
  overflow: hidden;
  box-shadow: 0 25px 50px -12px rgb(0 0 0 / 25%);
}
.ui-dialog[open] {
  display: flex;
  flex-direction: column;
}
.ui-dialog::backdrop {
  background: rgb(0 0 0 / 40%);
}
.dialog-head {
  display: flex;
  align-items: center;
  padding: 8px 16px;
  line-height: 24px;
  justify-content: space-between;
  border-bottom: 1px solid color-mix(in srgb, var(--text) 10%, transparent);
}
.ui-dialog [data-close-dialog] {
  display: grid;
  place-items: center;
  flex: none;
  min-width: 0;
  min-height: 0;
  border: 0;
  border-radius: 50%;
  padding: 0;
  background: transparent;
  color: inherit;
  cursor: pointer;
  width: 24px;
  height: 24px;
  margin-right: -8px;
}
.dialog-body {
  overflow: auto;
  padding: 16px;
  font-size: 14px;
  line-height: 20px;
}
.dialog-body:where(:not(#st-icons *,#st-config *,#st-custom *)) > * {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 8px 16px;
  gap: 12px;
  min-height: 48px;
  overflow-wrap: anywhere;
}
.dialog-body > :first-child {
  border-radius: 12px 12px 0 0;
}
.dialog-body > :last-child {
  border-radius: 0 0 12px 12px;
}
.dialog-body > * + * {
  border-top: 1px solid var(--edge);
  min-height: 49px;
}
@media (prefers-reduced-motion: no-preference) {
  .ui-dialog[open] {
    animation: ui-modal 350ms ease-out;
  }
  @keyframes ui-modal {
    from {
      opacity: 0;
      transform: scale(0.95);
    }
  }
  @keyframes ui-sheet {
    from {
      transform: translateY(100%);
    }
  }
}
@media (max-width: 767.98px) {
  .ui-dialog {
    width: 100%;
    margin: auto 0 0;
    border-radius: 12px 12px 0 0;
    min-height: 40dvh;
    max-height: 85dvh;
  }
  .ui-dialog[open] {
    animation-name: ui-sheet;
  }
  .dialog-body {
    padding-bottom: calc(16px + env(safe-area-inset-bottom));
  }
}

:is(#app,body) .ui-select, :is(#logs,#connections,#proxies,#settings) :is(.ui-input,.ui-switch):where(:not([data-close-dialog])) {
  min-width: 0;
  min-height: 0;
  height: 32px;
  font-size: 14px;
  line-height: 20px;
  color: inherit;
  background: var(--panel);
  border: 1px solid var(--edge);
  border-radius: 10px;
  transition:
    border-color 200ms,
    background-color 200ms;
}
:is(#app,body) .ui-select {
  padding: 0 28px 0 12px;
}
:is(#app,body) .ui-select::after {
  content: '';
  width: 8px;
  height: 4px;
  right: 15px;
  top: 50%;
  background:
    linear-gradient(45deg, transparent 50%, currentColor 50%) left / 4px 4px no-repeat,
    linear-gradient(-45deg, transparent 50%, currentColor 50%) right / 4px 4px no-repeat;
}
:is(#app,body) .ui-select:is(:focus, [aria-expanded='true'])::after {
  scale: 1 -1;
  transform: translateY(50%);
}
@media (hover: hover) {
  :is(#app,body) .ui-select:hover, :is(#logs,#connections,#proxies,#settings) :is(.ui-input, .ui-switch):hover {
    border-color: color-mix(in srgb, var(--text) 18%, transparent);
  }
}
:is(#app,body) .ui-select:focus, :is(#logs,#connections,#proxies,#settings) :is(.ui-input, .ui-switch):focus {
  position: relative;
  z-index: 1;
  outline: none;
  border-color: var(--color-primary);
  box-shadow: 0 0 0 3px color-mix(in srgb, var(--color-primary) 16%, transparent);
}
:is(#logs,#connections,#proxies,#settings) input.ui-switch {
  appearance: none;
  width: 40px;
  height: 24px;
  margin: 0 0 0 auto;
  padding: 3px;
  border-radius: 12px;
  cursor: pointer;
  flex: none;
}
.ui-switch::before {
  content: '';
  display: block;
  width: 16px;
  height: 16px;
  border-radius: 50%;
  background: currentColor;
  opacity: 0.5;
}
.ui-switch:checked::before {
  translate: 16px;
  opacity: 1;
}
@media (prefers-reduced-motion: no-preference) {
  .ui-switch::before {
    transition:
      translate 320ms cubic-bezier(0.34, 1.4, 0.64, 1),
      opacity 320ms;
  }
}
.dialog-body > .ui-block {display:block}
.ui-menu[data-for=cn-tab-all] i {order:-1}
.ui-menu[data-for=cn-tab-all] [aria-selected=false]::before {content:"";width:16px;flex:none}
[data-sort-item]:not(:has([data-sort-handle]),:disabled),[data-sort-handle]{touch-action:none;cursor:grab;user-select:none}
[data-dragging]{opacity:.4}
[data-drop=down]{translate:0 6px}
[data-drop=right]{translate:6px 0}
@media(prefers-reduced-motion:no-preference){[data-sort-item]{transition:translate 150ms}}
.ui-notice:not(:empty) {
  position: fixed;
  bottom: calc(16px + max(var(--dock), env(safe-area-inset-bottom)));
  left: 50%;
  transform: translateX(-50%);
  padding: 8px 16px;
  border-radius: 12px;
  color: var(--panel);
  background: var(--text);
  z-index: 3;
}
.ui-check{appearance:none;width:16px;height:16px;border:1px solid var(--edge);border-radius:5px;cursor:pointer;display:grid;place-items:center;flex:none}.ui-check:checked{background:var(--color-primary)}.ui-check:checked:after{content:"";width:5px;height:9px;border:solid var(--color-primary-content,var(--panel));border-width:0 2px 2px 0;transform:translateY(-1px) rotate(45deg)}
.ui-confirm .dialog-body>p{display:block;margin:0;min-height:0;padding:0;overflow-wrap:anywhere}
.ui-confirm .dialog-body>.ui-confirm-actions{justify-content:flex-end;gap:8px;min-height:0;padding:16px 0 0;border:0}
.ui-confirm .ui-confirm-actions button{width:auto;margin:0;white-space:nowrap;height:32px;min-height:0;padding:0 16px;border-radius:10px;background:var(--background)}
.ui-confirm .ui-confirm-actions [data-confirm]{background:light-dark(#ff3b30,#ff453a);color:#fff}
#cn-labels #cn-ips{display:none}
#cn-labels #cn-label-list{display:block;padding:0;border:0}
#cn-labels .dialog-body .cn-label-edit{display:grid;grid-template-columns:16px minmax(0,1fr) auto 32px;gap:6px 8px;align-items:center;padding:10px;border:1px solid var(--edge);border-radius:12px;margin-bottom:8px}
#cn-labels .dialog-body #cn-draft{border-style:dashed}
#cn-labels [data-label-key]{grid-column:2/4}
#cn-labels [data-label-value]:not(:has(~[data-names])){grid-column:2/5}
#cn-labels .cn-label-edit button{height:32px;min-height:0;border:0;border-radius:50%;padding:0;background:none;color:inherit;cursor:pointer}
#cn-labels i,#cn-labels .cn-label-edit button{display:grid;place-items:center}
#cn-labels svg{width:16px;height:16px}
#cn-labels [data-names]{font-size:12px;opacity:.6;white-space:nowrap;max-width:min(192px,28vw);overflow:hidden;text-overflow:ellipsis}
#cn-labels [popover]{inset:auto;margin:0;position:fixed;min-width:168px;max-width:min(272px,90vw);max-height:40dvh;overflow:auto;background:var(--panel);color:var(--text);border:1px solid var(--edge);border-radius:10px;box-shadow:0 6px 20px #0002;padding:6px}
#cn-labels [popover] label{display:flex;align-items:center;padding:6px;gap:8px;overflow-wrap:anywhere}
#cn-labels [popover] input{height:18px;width:18px;min-height:0}
#cn-labels small{display:none;grid-column:2/5;color:light-dark(#ac2319,#ffa49a)}
#cn-labels [aria-invalid=true]~small{display:block}
#cn-labels [aria-invalid=true]{border-color:light-dark(#ac2319,#ffa49a)}

/* 设置页返修样式 · 对 52a3005d · 编号对应 控件尺寸对照.md 第一节
   作为一整块放在 controls.css 最后面。已在这个包上整块注入试过。
   1、12～14、18 也作用在其他页打开的确认框、后端列表、来源标签 */

/* 1 确认框 */
.ui-confirm .ui-confirm-actions :is([data-close-dialog],[data-confirm]){width:52px;min-width:52px;padding-inline:0}
html[lang^=en] .ui-confirm .ui-confirm-actions button{width:auto;padding-inline:12px}
#shared-confirm .dialog-body{padding-inline:24px}
#shared-confirm[data-import] label{padding-inline:0}
#shared-confirm.ui-confirm input#confirm-auto[type=checkbox]{width:20px;height:20px;margin:0}

/* 2 769～971 单栏 */
@media(min-width:769px){#settings:not(.wide) article{max-width:720px;width:calc(100% - 48px);margin:24px auto}}

/* 3 透明度、毛玻璃强度 */
#settings article .st-field:has(input[type=range]){gap:0}
#settings article .st-field input[type=range]{flex:0 0 192px}
@media(max-width:768px){#settings article .st-field:has(input[type=range]){flex:0 0 192px;min-width:192px}}

/* 4 快捷键每行的重置 */
#settings #st-keys [data-reset-key]:not([data-reset-key=all]){min-width:52px}

/* 5 面板配置弹窗 */
#st-config #st-error:empty{display:none}
#st-config .dialog-body>*{min-height:0;border-top:0}
#settings #st-config h3{line-height:16px}
#settings #st-config .st-field{flex:0 0 auto}
#settings #st-config #import-settings-url{flex:0 0 174px;width:174px}
#settings #st-config #st-url-reset{min-width:52px;margin-left:8px}
#settings #st-config label.st-row [data-tip]{margin-left:8px}
@media(max-width:640px){#settings #st-config .st-row:has(#import-settings-url){row-gap:4px}}

/* 6 连接失败 */
#be-failure[open]{padding:20px 24px;min-height:0}
#be-failure header{height:24px;align-items:flex-start;gap:12px;margin:0;padding:0}
#be-failure header svg{width:40px;height:40px;padding:10px;flex:none}
#be-failure header+div,#be-failure header+div+small{margin:-12px 0 0 52px;line-height:20px;font-size:14px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
#be-failure header+div+small{line-height:16px;font-size:12px}
#be-failure footer button{flex:none;width:calc(50% - 4px);min-width:0;height:32px;min-height:0;padding-block:0;border:0}
#be-failure header+div{color:color-mix(in srgb,var(--text) 60%,transparent)}
#be-failure p{font-size:12px;line-height:20px;padding-inline:12px}
#be-failure h4{margin:0;height:16px;line-height:16px}
#be-failure [data-action^=be-switch]+[data-action^=be-switch]{margin-top:-8px}

/* 7 自定义设置页 */
#settings #st-custom .dialog-body>p{margin:0 0 16px;color:color-mix(in srgb,var(--text) 55%,transparent)}
#settings #st-custom [data-preset]{padding-inline:12px;min-width:80px;margin-right:8px}
#settings #st-custom [data-preset]+details{margin-top:16px}
#settings #st-custom details[open]>summary{height:49px;border-bottom:1px solid var(--edge)}
#settings #st-custom summary input.ui-switch{width:33px;height:20px;min-height:0;flex:none}
#settings #st-custom summary input.ui-switch::before{width:14px;height:14px}
#settings #st-custom summary input.ui-switch:checked::before{translate:13px}
#settings #st-custom details label{min-height:44px;line-height:20px;padding-block:0;box-sizing:border-box}
#settings #st-custom label input[type=checkbox]{margin:0}
#settings #st-custom label:first-child{border-top:0}
@media(min-width:769px){
 #settings #st-custom label:nth-child(2){border-top:0}
 #settings #st-custom label:nth-child(odd){border-right:1px solid var(--edge)}
 #settings #st-custom label:nth-child(even){border-left:0}
 #st-icons,#st-custom{max-height:calc(100dvh - 49px)}
}

/* 8 自定义 CSS */
#st-css .dialog-body{padding-inline:24px}
#settings #st-css .dialog-body>small{padding-inline:0}
#settings #st-css textarea{padding-inline:12px}
#settings #st-css footer{margin-inline:-24px;padding-inline:8px}

/* 9 图标弹窗的新增行 */
#settings .st-icon[data-index=new]{gap:12px}

/* 10 后端那一行 */
#settings .st-backend a{gap:8px;padding-left:4px}
#settings .st-backend a small{margin-left:-8px}
#settings .st-backend #be-version{margin-left:-4px}
.be-row em,#settings .st-backend a small{line-height:14px;height:16px;padding:1px 8px;font-size:10px}

/* 11 后端下拉 */
#backend-menu{padding-bottom:8px}
#backend-menu>button{margin-top:5px}
#backend-menu .be-row em{margin-left:auto}
#backend-menu .be-row small:empty{display:none}

/* 12 后端列表的把手 */
#be-manager .be-row [data-sort-handle]{width:16px;min-width:16px;padding:0;margin-left:0}

/* 13 后端列表、新增、编辑的高度 */
#be-manager .dialog-head{margin-bottom:20px}
#be-manager:has(.dialog-body) .dialog-head{margin-bottom:12px}
#be-manager footer{margin-top:12px}

/* 14 来源标签和适用后端 */
#cn-labels .cn-label-edit:last-child{margin-bottom:0}
#cn-labels #cn-label-list:empty{display:none}
#cn-labels [popover]{width:max-content;min-width:0}
#cn-labels [popover]:popover-open{display:grid;gap:8px;padding:9px 11px}
#cn-labels [popover] label{height:20px;min-height:0;padding:0;gap:8px}
#cn-labels [popover] input[type=checkbox]{margin:0}

/* 15 品牌行、顶栏后端名字、手机大标题 */
#settings .st-brand{padding-inline:4px;padding-bottom:8px;gap:10px}
#settings:not(.wide) .st-status{margin-left:8px}
#settings.index article h2{padding-left:4px}

/* 16 面板更新、手机 GeoIP 的行高 */
#settings article .st-row:has(#updates) small{line-height:19.5px}
@media(min-width:769px){#settings article .st-row:has(#updates) small{margin-top:4px}}
@media(max-width:768px){
 #settings article .st-row:has(#updates){gap:8px}
 #settings article .st-row:has(input[type=url]){row-gap:6px;padding-block:9px}
}

/* 17 搜索 */
#settings #st-clear{right:13px;width:24px}
#settings #st-clear svg{width:14px;height:14px}
#settings #st-query{padding-right:36px}
#settings #st-results p{margin:0;padding:25px 0}

/* 18 弹窗标题的字 */
#settings .dialog-head strong,#be-manager .dialog-head,#cn-labels .dialog-head strong{font-size:16px}

/* 19 769～820 宽的 GeoIP */
@media(min-width:769px) and (max-width:820px){
 #settings article .st-field:has(input[type=url]){flex-shrink:1;flex-basis:300px}
 #settings article .st-field:has(#geoip-asn-database-url){flex-basis:297px}
}

/* 21 滑块的样子。圆角跟着主题走，和原版一样 */
#settings article .st-field input[type=range]{appearance:none;height:24px;background:none;border:0;border-radius:calc(var(--radius-selector,.5rem) + 4px);overflow:hidden;color:var(--color-base-content,var(--text));cursor:pointer}
#settings article .st-field input[type=range]:focus-visible{outline:2px solid;outline-offset:2px}
#settings article .st-field input[type=range]::-webkit-slider-runnable-track{height:12px;border-radius:var(--radius-selector,.5rem);background:color-mix(in oklab,currentColor 10%,transparent)}
#settings article .st-field input[type=range]::-webkit-slider-thumb{appearance:none;box-sizing:border-box;position:relative;top:50%;translate:0 -50%;width:24px;height:24px;border:4px solid;border-radius:calc(var(--radius-selector,.5rem) + 4px);background:var(--color-base-100,var(--panel));box-shadow:-204px 0 0 192px}
/* Firefox，没试过 */
#settings article .st-field input[type=range]::-moz-range-track{height:12px;border-radius:var(--radius-selector,.5rem);background:color-mix(in oklab,currentColor 10%,transparent)}
#settings article .st-field input[type=range]::-moz-range-thumb{box-sizing:border-box;width:24px;height:24px;border:4px solid;border-radius:calc(var(--radius-selector,.5rem) + 4px);background:var(--color-base-100,var(--panel));box-shadow:-204px 0 0 192px}
/* 高对比度模式 */
@media(forced-colors:active){#settings article .st-field input[type=range]::-webkit-slider-runnable-track{border:1px solid}}
@media(forced-colors:active){#settings article .st-field input[type=range]::-moz-range-track{border:1px solid}}

/* 22 光标在框里时，框内的叉也要点得到 */
#settings .st-field [data-clear],#settings .st-icon [data-icon=clear]{z-index:2}
/* 可选：手机“面板背景”照原版另起一行。用的话接在 返修样式.css 后面 */
@media(max-width:768px){
 #settings article .st-row:has(#custom-background-image){flex-wrap:wrap;gap:12px 0}
 #settings article .st-row:has(#custom-background-image) .st-field{flex:0 0 100%;max-width:100%}
 #settings article .st-row:has(#custom-background-image) label{flex:0 0 100%}
 #settings article .st-field #custom-background-image{flex:1 1 0;width:auto;min-width:0}
}
/* 设置页返修样式 · 补 · 对 b3a4c52a · 编号接着 返修样式.css 往下排
   整块贴在 controls.css 最后面，接在现有内容之后。已真接在包里这个位置试过 */

/* 23 连接失败：高度不够时各块不压扁，整张卡片自己滚动 */
#be-failure header,#be-failure header+div,#be-failure header+div+small{flex:none}
#be-failure [data-action^=be-switch]{gap:6px}

/* 24 侧栏打开的后端下拉：名字太长时省略，徽标不换行 */
#backend-menu .be-row button>span{position:relative;display:block;min-width:0;padding-right:93px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
#backend-menu .be-row em{position:absolute;right:0;top:50%;translate:0 -50%;margin:0}

/* 25 英文、窄手机：滑块让位给名称，名称不断开 */
@media(max-width:768px){
 #settings article .st-row:has(input[type=range])>label{flex:none}
 #settings article .st-field:has(input[type=range]){flex:0 1 192px;min-width:0;max-width:none}
 #settings article .st-field input[type=range]{flex:0 1 192px;min-width:0}
}

/* 26 横屏手机（宽 640～767）：后端列表、新增、编辑弹窗居中，不贴左边 */
@media(max-width:767.98px){#be-manager{margin-inline:auto}}

/* 27 英文、窄手机的首次连接页：NodeKeep 不拆开，放不下时“面板配置”换到下一行 */
#be-start>header{flex-wrap:wrap}
#be-start>header>div{flex:1 1 84px;min-width:84px;overflow-wrap:normal}

/* 28 首次连接页的“配置”标题：照原版 18 号，去掉下面多出的横线，和下一行隔 16；手机卡片上下留白 20 */
#be-start{padding-block:20px}
#be-start>header{gap:12px}
#be-setup .dialog-head{margin:0 0 16px;padding:0;border:0;height:28px;font-size:18px;font-weight:400;line-height:28px}
#be-setup form>div:first-child>small{margin-top:4px}
/* 设置页小样式 · 对 288202cc · 编号接着 controls.css 里已有的 1～28 往下排
   整块贴在 web/controls.css 最后面。只动样式，照 beta.14 */

/* 29 分类列表（ 1）：线拉直，左右留白 16，箭头变淡，图标框去影子，行高和标题位置 */
#settings.index article button{padding:10px 16px;border-radius:0}
#settings.index article button:first-child{border-radius:12px 12px 0 0;min-height:74px}
#settings.index article button:last-child{border-radius:0 0 12px 12px}
#settings.index article button:is(:hover,:active){background:none}
@media(hover:hover){#settings.index article button:hover{background:color-mix(in srgb,var(--background) 60%,transparent)}}
#settings.index article button:focus-visible{outline-offset:-2px}
#settings.index article button small{margin-top:2px}
#settings.index article button>svg{opacity:.35}
#settings.index article i{box-shadow:none}

/* 30 状态行（ 2）：首次连接、新增、编辑共用。图标在外，标签缩小成浅底，折行缩进，重试对第一行 */
.be-card [role=status]{align-items:flex-start;gap:8px;margin-top:4px}
#be-start [role=status]{margin-top:0}
.be-card #be-state{position:relative;flex:1;min-width:0;margin:0;line-height:20px;color:color-mix(in srgb,var(--text) 60%,transparent)}
.be-card #be-state:not(:empty){padding-left:24px}
.be-card #be-state[data-phase=failed]{color:var(--color-error,light-dark(#ff3b30,#ff453a))}
.be-card #be-state[data-phase=online]{color:light-dark(#218447,var(--color-success,#30d158))} /* 浅色有意比原版深，小字才看得清 */
.be-card #be-state[data-phase=password]{color:var(--theme-meta)}
#be-state svg{position:absolute;left:0;top:1px;margin:0}
#be-state b{height:16px;margin:0 9px 0 0;padding:0 7px;border:1px solid color-mix(in oklab,currentColor 10%,var(--color-base-100,var(--panel)));border-radius:var(--radius-selector,8px);background:color-mix(in oklab,currentColor 8%,var(--color-base-100,var(--panel)));font-size:10px;font-weight:500;line-height:14px;vertical-align:middle}
.be-card [role=status] [data-action=be-retry]{padding:0 8px;font-size:11px;font-weight:600}
/* 检测中：没有子元素就是在检测；存储失败那句除外，那时“重试”是藏着的 */
.be-card #be-state:not(:empty,:has(*),[data-phase=failed]),.be-card [role=status]:has([data-action=be-retry]:not([hidden])) #be-state:not(:empty,:has(*)){color:color-mix(in srgb,var(--text) 60%,transparent)}
.be-card #be-state:not(:empty,:has(*),[data-phase=failed])::before,.be-card [role=status]:has([data-action=be-retry]:not([hidden])) #be-state:not(:empty,:has(*))::before{content:"";position:absolute;left:2px;top:4px;width:12px;height:12px;border:2px solid;border-right-color:transparent;border-radius:50%;animation:be-spin .8s linear infinite}

/* 检测中不显示“重试”，和原版一样。用透明，不丢焦点 */
.be-card #be-state:not(:empty,:has(*))~[data-action=be-retry]{opacity:0;pointer-events:none}

/* 31 首次连接、后端弹窗：输入框、按钮、标题 */
.be-card input{padding-left:12px;border-radius:var(--radius-field,10px)}
.be-card input:focus{outline:0;box-shadow:0 0 0 3px color-mix(in srgb,var(--color-primary) 16%,transparent)}
.be-card input:focus:not([data-invalid]){border-color:var(--color-primary)}
.be-card :is(footer button,button.be-primary),#be-failure>button:not([data-action^=be-switch]){border:0;border-radius:var(--radius-field,10px);font-weight:600}
#be-manager footer button{padding-inline:12px}
#be-manager #backend-form footer{margin-top:4px}
.be-card .be-primary:disabled{opacity:1;background:color-mix(in srgb,var(--text) 10%,transparent);color:color-mix(in srgb,var(--text) 20%,transparent)}
#be-start>header{border-color:color-mix(in srgb,var(--text) 10%,transparent)}
#be-start>header small{margin:-2px 0 2px}
#be-manager .dialog-head{font-weight:700;border-color:color-mix(in srgb,var(--text) 10%,transparent)}
#be-manager .dialog-head button{display:grid;place-items:center}
#be-manager:has(#backend-form) .dialog-head{margin-bottom:16px}
#backend-form>div:first-child>small{margin-top:4px}
@media(max-width:768px){#be-start .be-address .ui-select{padding-right:28px}#be-start .be-address .ui-select::after{right:15px}}
.be-card label>span:has([data-tip]){display:flex;align-items:center;gap:4px}

/* 32 后端列表、后端下拉、连接失败 */
#be-manager .be-row button[data-action^=be-switch]{padding-left:0}
#be-manager>.be-primary{display:flex;align-items:center;justify-content:center;gap:6px}
#be-manager .be-row span{gap:4px 6px}
#backend-menu{padding-bottom:4px}
#backend-menu .be-row{border-radius:6px}
#backend-menu>button{position:relative;margin-top:9px;border-top:0;border-radius:6px}
#backend-menu>button::before{content:"";position:absolute;inset:-5px 4px auto;height:1px;background:color-mix(in srgb,var(--text) 10%,transparent)}
#backend-menu>button svg{opacity:.6}
.be-row em{opacity:1;color:color-mix(in srgb,var(--text) 60%,transparent);font-weight:400}
.be-row em,#settings .st-backend a small{border-radius:8px}
#be-failure[open]{border-radius:12px;box-shadow:0 10px 15px -3px rgb(0 0 0/10%),0 4px 6px -4px rgb(0 0 0/10%)}
#be-failure h4{gap:16px;font-weight:400;color:inherit}
#be-failure h4:before,#be-failure h4:after{height:2px;background:color-mix(in srgb,var(--text) 10%,transparent)}
#be-failure [data-action^=be-switch]{gap:8px;padding-inline:8px}
#be-failure [data-action^=be-switch] svg:first-child{opacity:.4}
#be-failure [data-action^=be-switch] svg:last-child{opacity:.3}

/* 33 手机、单栏顶上：竖线、后端名字、返回 */
#settings:not(.wide) button.st-status{position:relative;border-left:0;overflow:visible;margin-left:9.6px;color:color-mix(in srgb,var(--text) 65%,transparent)}
#settings:not(.wide) .st-status::before{content:"";position:absolute;left:-7.6px;top:50%;width:1px;height:16px;translate:0 -50%;background:color-mix(in srgb,var(--text) 30%,transparent)}
#settings:not(.wide) aside strong{font-weight:600}
#settings #st-back{width:32px;padding:0}
#settings #st-back svg{width:20px;height:20px}

/* 34 搜索框和结果 */
.st-search>svg{left:13px}
#settings #st-query{padding-left:36px}
#settings #st-results:not(:empty){border:1px solid var(--edge)}
#settings #st-results :is(h4,button small){line-height:16px}
[data-wall] #settings #st-results:not(:empty){background:var(--color-base-100)}
#settings #st-results p{padding-block:24px}
#settings #st-results button svg{opacity:.55}
#settings #st-results button svg:last-child{opacity:.3}

/* 35 整页的线、字重、圆角、输入框左边、问号 */
#settings{--edge:color-mix(in srgb,var(--text) 8%,transparent)}
#settings button:not(.ui-select,[data-option]):active{background:color-mix(in srgb,var(--text) 10%,transparent)}
#settings h3{font-weight:400}
#settings #st-customize,#settings dialog footer :is(button:not(.ui-select),a),#shared-confirm .ui-confirm-actions button,#settings #st-keys [data-reset-key]{font-weight:600}
#settings :is(.st-row,.st-field) button:not(.ui-select,.st-help,[data-clear]),#settings :is(#updates,[data-preset],dialog footer button:not(.ui-select),dialog footer a,#st-keys [data-reset-key]),#shared-confirm .ui-confirm-actions button,#settings .st-backend button{border-radius:var(--radius-field,10px)}
#settings .st-field :is(#default-theme-trigger,#custom-background-image),#settings #st-config #import-settings-url{border-radius:var(--radius-field,10px) 0 0 var(--radius-field,10px)}
#settings .st-field button:is(#st-add-theme,#st-upload),#settings #st-config [data-action=import-url]{border-radius:0 var(--radius-field,10px) var(--radius-field,10px) 0}
#settings :is(.st-row,.st-field) button:not(.ui-select,.st-help,[data-clear]),#settings #updates{background:var(--background)}
:is(#settings,#cn-labels) .ui-input{padding-left:12px}
#settings .st-row .st-help,#settings #st-config label.st-row [data-tip]{opacity:.4}
#settings #st-config label.st-row [data-tip]{translate:0 -1px}
#settings .st-card>*+*{border-top-color:var(--edge)}
#settings .st-row.sub{background-clip:padding-box}
#settings .st-card,#settings .st-card>:only-child{border-radius:12px}
#settings .st-card>:first-child:not(:only-child){border-radius:12px 12px 0 0}
#settings .st-card>:last-child:not(:only-child){border-radius:0 0 12px 12px}
.st-card>.st-row:first-child:not(:last-child){min-height:47px}
.st-card>.st-row:last-child:not(:first-child){min-height:49px}
[data-wall] #settings article{border-radius:16px}
#settings .st-brand{padding-block:1px 12px}
#settings .st-brand code{font-family:inherit}
#settings.wide .st-brand{padding-bottom:13px}
#settings .st-brand small{line-height:16px;margin-top:-1px}

/* 36 “后端”那一行 */
#settings .st-backend a svg{margin-right:-4px}
#settings .st-backend a small{margin-left:-4px;color:color-mix(in srgb,var(--text) 70%,transparent)}
#settings .st-backend button{padding-inline:12px}
#settings .st-backend button svg{opacity:.5}

/* 37 其余弹窗 */
#settings #st-keys p{color:color-mix(in srgb,var(--text) 70%,transparent)}
#settings #st-custom label{gap:12px}
#settings #st-custom summary>svg:last-child{opacity:.4}
#settings #st-code{background:var(--panel);border-radius:var(--radius-field,10px)}
#settings .st-icon button[data-icon=upload]{border-radius:6px}
#settings .st-icon[data-index=new] button[data-icon=upload] svg{width:20px;height:20px;opacity:.4}
#st-icons .dialog-body{padding-top:24px}
#cn-labels .dialog-body .cn-label-edit{border-color:color-mix(in srgb,var(--text) 10%,transparent)}
#cn-labels .cn-label-edit>i:not(:first-child) svg{opacity:.4}
#cn-labels .cn-label-edit button[popovertarget]{background:var(--background);border-radius:var(--radius-field,10px)}
#settings #st-config .dialog-head [data-action=reset-settings]{padding:0 8px;font-size:11px;font-weight:600}
#shared-confirm .ui-confirm-actions button{border:0}
#shared-confirm[data-import] .dialog-body>strong{font-size:16px}
#ui-messages .switch-name{font-weight:500}
#st-theme .dialog-body>:not(footer){border-top-color:transparent}
#st-theme footer,#st-css footer{border-color:var(--background)}
#st-icons .dialog-body>:not(.st-icon){border-top-color:transparent}
@media(max-width:768px){#settings article .st-row:has(#updates){padding-top:8px}#settings article .st-row:has(#updates) small{margin-top:4px}}

/* 38 悬停、按下、键盘聚焦：按钮变深，输入框边变深，圈加粗。触屏没有悬停，和原版一样 */
#be-manager :is(.dialog-head,.be-row) button:not([data-action^=be-switch],[data-sort-handle]){border-radius:50%}
@media(hover:hover){
 :is(#settings :is(.st-row,.st-field,.st-backend) button:not(.ui-select,.st-help,[data-clear]),#settings :is(#updates,[data-preset],[data-reset-key],aside>button:not(.st-status),dialog footer :is(button:not(.ui-select,.st-main),a),.dialog-head button),:is(#be-manager,#be-failure,#be-start) button:not(.ui-select,.be-primary,[data-action^=be-switch],[data-sort-handle]),#shared-confirm [data-close-dialog]):hover{background:color-mix(in oklab,var(--background),#000 7%)}
 :is(#be-manager,#be-failure,#be-start) .be-primary:hover:not(:disabled){background:color-mix(in oklab,var(--color-primary),#000 7%)}
 #settings .st-main:hover{background:color-mix(in oklab,var(--color-primary),#000 7%)!important}
 #be-failure [data-action^=be-switch]:hover{background:var(--background)}
 .be-card input:hover:not(:focus,[data-invalid]){border-color:color-mix(in srgb,var(--text) 18%,transparent)}
}
:is(#settings :is(.st-row,.st-field,.st-backend) button:not(.ui-select,.st-help,[data-clear]),#settings :is(#updates,[data-preset],[data-reset-key],aside>button:not(.st-status),dialog footer :is(button:not(.ui-select,.st-main),a),.dialog-head button),:is(#be-manager,#be-failure,#be-start) button:not(.ui-select,.be-primary,[data-action^=be-switch],[data-sort-handle]),#shared-confirm [data-close-dialog]):active{background:color-mix(in oklab,var(--background),#000 5%)}
:is(#be-manager,#be-failure,#be-start) .be-primary:active:not(:disabled){background:color-mix(in oklab,var(--color-primary),#000 5%)}
:is(#settings :is(.st-row,.st-field,.st-backend) button:not(.ui-select,.st-help,[data-clear]),#settings :is(#updates,[data-preset],[data-reset-key],aside>button:not(.st-status),dialog footer :is(button:not(.ui-select,.st-main),a),.dialog-head button),:is(#be-manager,#be-failure,#be-start) button:not(.ui-select,.be-primary,[data-action^=be-switch],[data-sort-handle]),#shared-confirm [data-close-dialog]):focus-visible{outline:2px solid var(--text);outline-offset:2px;opacity:1}
#be-manager .be-primary:focus-visible,#be-start .be-primary:focus-visible{outline:2px solid var(--color-primary);outline-offset:2px}

/* 39 影子：手机顶栏、搜索结果、后端下拉 */
#settings:not(.wide) aside{box-shadow:0 1px 2px rgb(0 0 0/5%)}
#settings #st-results:not(:empty),#backend-menu{box-shadow:0 10px 15px -3px rgb(0 0 0/10%),0 4px 6px -4px rgb(0 0 0/10%)}

/* 40 灰字：占位字，浅色不动，深色和别的灰字一样；有背景图时灰字用正文加透明度，跟着背景走 */
:is(#settings,.be-card,#cn-labels) :is(input,textarea)::placeholder{color:light-dark(#757575,var(--theme-meta))}
[data-wall] :is(#settings,.be-card,#cn-labels){--st-sub:light-dark(color-mix(in srgb,var(--text) 68%,transparent),color-mix(in srgb,var(--text) 78%,transparent));--theme-meta:var(--st-sub)}
/* 有背景图时，代理、连接、日志三页的字 · 对 288202cc · 编号接着 设置页小样式/返修样式.css 的 29～40
   整块贴在 controls.css 最后面，接在第 40 段之后。每条都以 [data-wall] 开头，没有背景图时不起作用 */

/* 41 灰字：固定的灰换成正文加透明度，跟着背景走。只在三页里改变量，不动主题 */
:root[data-wall] :is(#proxies,#cn-proxies,#connections,#logs){
  --wall-sub:light-dark(color-mix(in srgb,var(--text) 68%,transparent),color-mix(in srgb,var(--text) 78%,transparent));
  --theme-meta:var(--wall-sub);--theme-count:var(--wall-sub);--theme-speed:var(--wall-sub);--theme-section:var(--wall-sub);
  --theme-protocol:light-dark(var(--wall-sub),color-mix(in srgb,var(--text) 68%,transparent));
  --muted:var(--wall-sub);--num:var(--wall-sub)
}
[data-wall] :is(#proxies,#connections,#logs) input::placeholder{color:var(--wall-sub)}

/* 42 节点里的延迟标签：选中的用不透明的底，不然和选中的底色混成灰；浅色没选中的至少九成厚，深绿深黄才压得住 */
[data-wall] .px-node .px-pill{background:light-dark(color-mix(in srgb,var(--color-base-100) max(90%,var(--wall-opacity)),transparent),var(--panel))!important}
[data-wall] .px-node[aria-checked=true] .px-pill{background:var(--color-base-100)!important}

/* 43 页顶工具栏、文件夹条的底和原版一样厚，新版原来只有一半到八成；没有速度时箭头不再减淡 */
[data-wall] :is(#px-top,#px-folders,#connections .cn-tools,#log-controls){background:var(--panel)}
[data-wall] .px-speed .zero svg{opacity:1}

/* 44 连接：页签的选中块用不透明的主色，没选中的字和小图标不要太淡 */
[data-wall] #connections .cn-tools .cn-tabs::before{background:var(--theme-solid)}
[data-wall] #cn-detail .cn-tabs button[aria-selected=true]{background:var(--theme-solid)}
[data-wall] #connections .cn-tabs button[aria-pressed=false]{opacity:.8}
[data-wall] #connections [data-op=scope][aria-pressed=false] svg{opacity:.7}
[data-wall] .cn-chips i{opacity:.7}

/* 45 提示：底和字都不跟着变透明 */
[data-wall] #ui-messages>div{background:var(--color-base-100)}
[data-wall] .ui-notice:not(:empty){color:var(--color-base-100)}

/* 46 手机底部导航：底和原版一样厚，新版原来又打了两折。外层的毛玻璃、光边、影子不动；
   去掉里面那层重复的毛玻璃，不然会叠出一块方角的深底 */
@media(max-width:768px){[data-wall] #rail{background:var(--background)}[data-wall] #primary-nav{backdrop-filter:none}}
/* 和代码一起加。单独加，桌面的切换提示会排乱 */
/* 等结果时的“保存”“提交”：样子和不能点一样，但焦点还在 */
:is(#be-manager,#be-start) .be-primary[aria-disabled=true]:is(*,:hover,:active){opacity:1;cursor:default;background:color-mix(in srgb,var(--text) 10%,transparent);color:color-mix(in srgb,var(--text) 20%,transparent)}
/* 延迟数字 */
.be-card #be-state .be-latency{display:inline;font-size:inherit;line-height:inherit;color:var(--theme-meta)}
/* “后端”那一行 */
#settings .st-backend a b{font-weight:600}
#settings .st-backend .st-version{white-space:nowrap;color:color-mix(in srgb,var(--text) 60%,transparent)}
#settings .st-backend #be-version{margin-left:0}
/* 连接失败页，焦点在弹窗上时不画圈 */
#be-failure:focus{outline:0}
/* 切换后端的提示：手机不变，新加的几样先藏起来；桌面分行 */
@media(max-width:768px){#ui-messages :is(.switch-title,.switch-version,.switch-dots,.switch-state>svg,.switch-state>.ui-spin){display:none}}
#ui-messages .switch-state :is(b,small){font:inherit}
@media(min-width:769px){
 #ui-messages [data-key=switch]{align-items:flex-start;padding:12px 12px 12px 28px}
 #ui-messages [data-key=switch]:before{left:12px}
 #ui-messages [data-key=switch]:after{background:none}
 #ui-messages [data-key=switch]>i,#ui-messages :is(.switch-address,.switch-state) b{display:none}
 #ui-messages [data-key=switch]>span{display:grid;gap:4px;flex:1;min-width:0;white-space:nowrap}
 #ui-messages :is(.switch-title,.switch-state){display:flex;align-items:center;gap:8px;font-size:12px;line-height:16px}
 #ui-messages .switch-title{min-height:20px}
 #ui-messages :is(.switch-title,.switch-address,.switch-state){color:var(--theme-meta)}
 #ui-messages [data-key=switch].info{--accent:var(--color-primary)}
 #ui-messages .switch-name{display:block;line-height:20px}
 #ui-messages .switch-address{font-size:12px;line-height:16px;overflow:hidden;text-overflow:ellipsis}
 #ui-messages .switch-state{margin-top:4px}
 #ui-messages .ok .switch-state{color:light-dark(#218447,var(--color-success,#30d158))}
 #ui-messages .switch-state :is(small,.switch-version){color:var(--theme-meta)}
 #ui-messages .switch-state>svg{display:block}
 #ui-messages .switch-state>.ui-spin{display:inline-flex;color:var(--color-primary)}
 #ui-messages .switch-version{display:inline;margin-left:auto}
 #ui-messages [data-key=switch]>button{width:24px;height:24px;margin:-2px -4px 0 0;border-radius:50%}
}
"###),

    ("logs.css", r###"#page:has(#logs) {
  flex: 1;
  display: flex;
  flex-direction: column;
  min-height: 0;
  border: 0;
  padding: 0;
  background: var(--background);
}
#page:has(#logs) h1 {
  display: none;
}
#logs {
  display: flex;
  flex-direction: column;
  min-height: 0;
  flex: 1;
  container-type: inline-size;
  --info: light-dark(#237ea3, #64d2ff);
  --warn: light-dark(#ac6200, #ff9f0a);
  --error: light-dark(#e71916, #ff453a);
  --trace: light-dark(#048632, #30d158);
  --debug: light-dark(#747479, #86868b);
  --muted: light-dark(#737374, #878789);
  --warning-bar: light-dark(#ff9500, #ff9f0a);
  --error-bar: light-dark(#ff3b30, #ff453a);
}
:root:where(:not([data-theme='system'])) #logs {
  --info: light-dark(
    oklch(from var(--color-info, #64d2ff) 0.557 min(c, 0.1) h),
    var(--color-info, #64d2ff)
  );
  --warning-bar: var(--color-warning, #ff9500);
  --error-bar: var(--color-error, #ff3b30);
  --warn: light-dark(oklch(from var(--warning-bar) 0.569 c h), var(--warning-bar));
  --error: light-dark(oklch(from var(--error-bar) 0.59 c h), var(--error-bar));
  --trace: light-dark(
    oklch(from var(--color-success, #30d158) 0.542 c h),
    var(--color-success, #30d158)
  );
  --debug: light-dark(
    oklch(from var(--color-accent, #86868b) 0.562 c h),
    var(--color-accent, #86868b)
  );
  --muted: color-mix(in oklab, var(--color-base-content, var(--text)) 62%, transparent);
}
#log-controls {
  position: relative;
  z-index: 2;
  flex: none;
  box-shadow: 0 1px 2px rgb(0 0 0 / 5%);
  background: color-mix(in srgb, var(--panel) 50%, transparent);
  backdrop-filter: blur(24px);
  display: flex;
  align-items: center;
  gap: 8px;
  padding: calc(8px + var(--safe-top)) 8px 8px;
}
#logs {
  --edge: color-mix(in srgb, var(--text) 8%, transparent);
}
#logs :is(button, input, select):where(:not([data-close-dialog])) {
  min-width: 0;
  min-height: 0;
  height: 32px;
  font-size: 14px;
  line-height: 20px;
  color: inherit;
  background: var(--panel);
  border: 1px solid var(--edge);
  border-radius: 10px;
  transition:
    border-color 200ms,
    background-color 200ms;
}
#logs button {
  cursor: pointer;
}
#logs button svg {
  pointer-events: none;
  width: 16px;
  height: 16px;
}
#logs #log-level-trigger {
  width: max-content;
  min-width: 120px;
  flex: none;
}
.log-query,
.log-actions,
.search-box,
.hide-check {
  display: flex;
  align-items: center;
}
.log-query {
  width: 384px;
  min-width: 0;
}
#logs #log-type-trigger {
  width: 144px;
  flex-shrink: 0;
  border-radius: 10px 0 0 10px;
}
.search-box {
  min-width: 0;
  flex: 1;
  position: relative;
  margin-left: -1px;
}
#logs #log-search {
  width: 100%;
  padding: 0 32px 0 12px;
  border-radius: 0 10px 10px 0;
}
.log-actions {
  margin-left: auto;
  gap: 8px;
}
#logs button:where(.log-actions button, #log-clear-search, #log-help, [data-delete]) {
  display: grid;
  place-items: center;
  width: 32px;
  padding: 0;
  border: 0;
  border-radius: 50%;
  background: transparent;
  flex: none;
}
#logs .log-actions button {
  background: var(--background);
}
#logs :is(#log-clear-search, [data-delete]) {
  height: 20px;
  width: 20px;
}
#logs #log-clear-search {
  position: absolute;
  right: 4px;
  z-index: 2;
}
#logs :is(#log-clear-search, [data-delete]) svg {
  width: 12px;
  height: 12px;
}
@media (hover: hover) {
  #logs .log-actions button:hover {
    background: var(--theme-hover,light-dark(#dfdfe0, #000));
  }
}
#logs .log-actions button:active {
  background: var(--theme-press,light-dark(#e5e5e7, #000));
  translate: 0 0.5px;
}
#logs .log-actions button:focus-visible {
  outline: 2px solid currentColor;
  outline-offset: 2px;
}
#log-scroll {
  overflow: auto;
  scrollbar-width: thin;
  scrollbar-color: color-mix(in srgb, var(--text) 35%, transparent) transparent;
  flex: 1;
  min-height: 0;
  position: relative;
  overflow-anchor: none;
}
#logs[data-style='card'] #log-scroll {
  --bar: 48px;
  margin-top: calc(-1 * (var(--bar) + var(--safe-top)));
  padding: calc(var(--bar) + var(--safe-top) + 12px) 12px calc(16px + var(--dock));
  scroll-padding-top: calc(var(--bar) + var(--safe-top));
}
@container (max-width:720.49px) {
  #logs[data-style='card'] #log-scroll {
    --bar: 88px;
  }
}
@media (max-width: 768px) {
  #log-controls {
    background: var(--panel);
  }
}
#log-rows {
  position: relative;
}
#log-rows > .log-tr {
  position: absolute;
  top: 0;
  width: 100%;
}
.log-item {
  position: relative;
  margin-bottom: 8px;
  display: grid;
  grid-template-columns: auto 1fr auto;
  align-items: baseline;
  grid-template-rows: 16px auto;
  gap: 4px 8px;
  padding: 10px 12px;
  background: var(--panel);
  border-radius: 12px;
  overflow: hidden;
  box-shadow: 0 1px 2px rgb(0 0 0 / 5%);
}
.log-item::before {
  content: '';
  position: absolute;
  inset: 0;
  pointer-events: none;
  box-shadow: inset 3px 0 var(--stripe, transparent);
  z-index: -1;
}
@media (hover: hover) {
  /* Fade the tint behind the stripe without repainting its color on every frame. */
  .log-item::after {
    content: '';
    position: absolute;
    inset: 0;
    pointer-events: none;
    z-index: -2;
    background: color-mix(in srgb, var(--background) 40%, transparent);
    opacity: 0;
    transition: opacity 150ms;
  }
  .log-item:hover::after {
    opacity: 1;
  }
}
.log-item .body {
  grid-column: 1/-1;
  min-width: 0;
  font-size: 14px;
  line-height: 1.375;
  overflow-wrap: break-word;
}
.log-item :is(.seq, .time) {
  color: var(--muted);
  font-size: 12px;
  line-height: 16px;
  font-variant-numeric: tabular-nums;
}
.log-item .type {
  font-size: 11px;
  line-height: 16px;
  letter-spacing: 0.025em;
}
#log-rows .type {
  text-transform: uppercase;
}
:is(.log-item, .log-tr)[data-level='info'] .type {
  color: var(--info);
}
:is(.log-item, .log-tr)[data-level='trace'] .type {
  color: var(--trace);
}
:is(.log-item, .log-tr)[data-level='debug'] .type {
  color: var(--debug);
}
:is(.log-item, .log-tr)[data-level='warning'] .type {
  color: var(--warn);
}
.log-item[data-level='warning'] {
  --stripe: var(--warning-bar);
}
.log-item:is([data-level='error'], [data-level='fatal'], [data-level='panic']) {
  --stripe: var(--error-bar);
}
:is(.log-item, .log-tr):is([data-level='error'], [data-level='fatal'], [data-level='panic']) .type {
  color: var(--error);
}
#logs {
  --cell-x: 12px;
  --cell-y: 8px;
}
#logs[data-size='small'] {
  --cell-x: 8px;
  --cell-y: 4px;
}
#log-header,
.log-tr {
  display: grid;
  grid-template-columns: 4rem 6rem 6rem minmax(0, 1fr);
  align-items: center;
  min-height: 36px;
  min-width: 42rem;
  font-size: 14px;
}
#log-header {
  position: sticky;
  top: 0;
  z-index: 1;
  background: var(--panel);
  font-weight: 700;
  line-height: 21px;
  min-height: 0;
  height: calc(21px + 2 * var(--cell-y));
  color: color-mix(in srgb, var(--text) 60%, transparent);
  border-bottom: 1px solid transparent;
}
#logs #log-header button {
  width: 100%;
  justify-content: start;
  display: flex;
  align-items: center;
  gap: 4px;
  border: 0;
  height: auto;
  font: inherit;
  white-space: nowrap;
}
#logs #log-header button,
#log-content-header,
.log-tr > span {
  padding: var(--cell-y) var(--cell-x);
}
#log-header svg {
  display: none;
  flex: none;
}
#log-header [aria-sort='ascending'] svg:first-of-type,
#log-header [aria-sort='descending'] svg:last-of-type {
  display: block;
}
.log-tr > span {
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
}
.log-tr > span {
  line-height: 20px;
  height: 36px;
  align-content: center;
}
#logs[data-style='table'] #log-scroll {
  margin: 12px 12px calc(12px + var(--dock));
  border-radius: 12px;
  box-shadow: 0 1px 2px rgb(0 0 0 / 5%);
  background: var(--panel);
}
.log-tr .type > span {
  font-size: 12px;
  line-height: 16px;
  letter-spacing: 0.3px;
}
.log-tr :is(.seq, .time) {
  font-variant-numeric: tabular-nums;
}
.log-tr .seq {
  color: color-mix(in srgb, var(--text) 50%, transparent);
}
.log-tr[data-even] {
  background: color-mix(in srgb, var(--text) 3%, transparent);
}
@media (hover: hover) {
  .log-tr:hover {
    background: color-mix(in srgb, var(--text) 10%, transparent);
  }
}
#logs[data-style='card'] #log-header {
  display: none;
}
#logs[data-style='table'] #log-rows {
  min-width: 42rem;
}
#logs[data-style='card'] #log-empty {
  background: var(--panel);
  padding: 12px;
  font-size: 14px;
  line-height: 20px;
  border-radius: 12px;
  box-shadow: 0 1px 2px rgb(0 0 0 / 5%);
}
#logs[data-style='card'] #log-empty svg {
  display: none;
}
#logs[data-style='table'] #log-empty:not([hidden]) {
  min-width: 42rem;
  height: 22.5rem;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 0.75rem;
  padding: 0;
  color: color-mix(in srgb, var(--text) 50%, transparent);
}
#log-empty svg {
  width: 2.5rem;
  height: 2.5rem;
  opacity: 0.6;
}
#logs mark {
  color: black;
  background: #ffdf20;
  border-radius: 2px;
}
#logs .ui-menu [role='option'] span {
  line-height: calc(20 / 14);
}
#logs :is(#log-style-trigger, #log-limit) {
  min-height: 32px;
  height: auto;
  line-height: calc(20 / 14);
}
#logs #log-style-trigger {
  width: max(96px, 4ch + 44px);
  flex: none;
}
#log-limit {
  width: max(80px, 5ch + 1.1rem + 4px);
  flex: none;
}
#log-rule {
  width: min(189px, 55%);
  max-width: 256px;
}
.dialog-body .hide-check {
  justify-content: start;
  gap: 8px;
}
#logs #log-help {
  width: 16px;
  height: 16px;
  color: color-mix(in srgb, var(--text) 40%, transparent);
}

@media (max-width: 767.98px) {
  #log-rule {
    width: min(128px, 50%);
  }
}
#logs #log-dismiss {
  margin-left: 8px;
  background: transparent;
  border-color: currentColor;
}
/* At 721–727px beta.14 spends the right inset before shrinking either filter. */
@container (min-width: 720.5px) {
  #log-controls {
    padding-right: clamp(0px, 100cqi - 720px, 8px);
  }
}
@container (max-width: 720.49px) {
  #log-controls {
    flex-wrap: wrap;
  }
  #logs #log-level-trigger {
    width: max-content;
    min-width: min(96px, 100% - 176px);
    max-width: calc(100% - 176px);
    flex: none;
  }
  /* Leave five 32px targets and at least 2px between actions at large text sizes. */
  .log-actions {
    flex: 1;
    max-width: 192px;
    min-width: 168px;
    justify-content: space-between;
    gap: 0;
  }
  .log-query {
    order: 1;
    width: 100%;
  }
  #logs #log-type-trigger {
    width: min(160px, 45%);
  }
}
@container (max-width: 350px) {
  #logs #log-level-trigger {
    padding-inline: 3px 16px;
  }
  #logs #log-level-trigger::after {
    right: 4px;
  }
}
:root[data-theme='light'] #logs {
  --muted: #737374;
  --info: #237ea3;
  --warn: #ac6200;
  --error: #e71916;
  --trace: #048632;
  --debug: #747479;
  --warning-bar: #ff9500;
  --error-bar: #ff3b30;
}
:root[data-theme='dark'] #logs {
  --muted: #878789;
  --info: #64d2ff;
  --warn: #ff9f0a;
  --error: #ff453a;
  --trace: #30d158;
  --debug: #86868b;
  --warning-bar: #ff9f0a;
  --error-bar: #ff453a;
}
:root[data-theme='light-neutral'] #logs {
  --muted: #72716e;
  --info: #64748b;
  --warn: #8b6e43;
  --error: #9f635e;
  --trace: #5d7967;
  --debug: #57534e;
  --warning-bar: #b39468;
  --error-bar: #a86b66;
}
:root[data-theme='dark-neutral'] #logs {
  --muted: #8d8d8d;
  --info: #94a3b8;
  --warn: #cc9c1f;
  --error: #ea6164;
  --trace: #25a26b;
  --debug: #928e88;
  --warning-bar: #cc9c1f;
  --error-bar: #c43e45;
}
:root[data-theme='halloween'] #logs {
  --muted: #828180;
  --info: #6382bf;
  --warn: #d97708;
  --error: #f35248;
  --trace: #18a34a;
  --debug: #42aa00;
  --warning-bar: #d97708;
  --error-bar: #f35248;
}
:root[data-theme='forest'] #logs {
  --muted: #848282;
  --info: #00b5ff;
  --warn: #ffbe00;
  --error: #ff5861;
  --trace: #00a96e;
  --debug: #1fb8ab;
  --warning-bar: #ffbe00;
  --error-bar: #ff5861;
}
:root[data-theme='dracula'] #logs {
  --muted: #929396;
  --info: #8be9fd;
  --warn: #f1fa8c;
  --error: #ff5958;
  --trace: #51fa7b;
  --debug: #ffb86c;
  --warning-bar: #f1fa8c;
  --error-bar: #ff5555;
}
:root[data-theme='night'] #logs {
  --muted: #7c808b;
  --info: #0ca5e9;
  --warn: #f4bf51;
  --error: #fb7085;
  --trace: #2ed4bf;
  --debug: #f471b5;
  --warning-bar: #f4bf51;
  --error-bar: #fb7085;
}
:root[data-theme='dim'] #logs {
  --muted: #889ca6;
  --info: #28ebff;
  --warn: #efd057;
  --error: #ffae9b;
  --trace: #62efbd;
  --debug: #c792e9;
  --warning-bar: #efd057;
  --error-bar: #ffae9b;
}
:root[data-theme='nord'] #logs {
  --muted: #656a74;
  --info: #83607d;
  --warn: #836626;
  --error: #aa4e58;
  --trace: #597244;
  --debug: #3c7381;
  --warning-bar: #ebcb8b;
  --error-bar: #bf616a;
}
:root[data-theme='sunset'] #logs {
  --muted: #728798;
  --info: #89e0eb;
  --warn: #f1c892;
  --error: #febbbd;
  --trace: #addfad;
  --debug: #b387fa;
  --warning-bar: #f1c892;
  --error-bar: #febbbd;
}
:root[data-theme='abyss'] #logs {
  --muted: #8c826f;
  --info: #00bafe;
  --warn: #ffbf00;
  --error: #f04e4f;
  --trace: #01df72;
  --debug: #848485;
  --warning-bar: #ffbf00;
  --error-bar: #f04e4f;
}
:root[data-theme='cupcake'] #logs {
  --muted: #76677b;
  --info: #2f76a4;
  --warn: #916900;
  --error: #e00147;
  --trace: #048154;
  --debug: #8d693d;
  --warning-bar: #eeaf00;
  --error-bar: #fe1c55;
}
:root[data-theme='dark-daisyui5'] #logs {
  --muted: #828c92;
  --info: #00bafe;
  --warn: #fcb700;
  --error: #ff637d;
  --trace: #00d390;
  --debug: #00d3bb;
  --warning-bar: #fcb700;
  --error-bar: #ff637d;
}
:root[data-theme='light-monet'] #logs {
  --muted: #6b727b;
  --info: #287ca4;
  --warn: #996d00;
  --error: #d4395a;
  --trace: #008559;
  --debug: #038475;
  --warning-bar: #fcb700;
  --error-bar: #ff637d;
}
:root[data-theme='dark-monet'] #logs {
  --muted: #848b97;
  --info: #00bafe;
  --warn: #fcb700;
  --error: #ff637d;
  --trace: #00d390;
  --debug: #00cdb7;
  --warning-bar: #fcb700;
  --error-bar: #ff637d;
}

@media (max-width: 768px) and (prefers-reduced-motion: no-preference) {
  #logs[data-motion] .log-item[data-enter] {
    animation: log-enter 400ms cubic-bezier(0.32, 0.72, 0, 1);
  }
  @keyframes log-enter {
    from {
      opacity: 0.5;
      scale: 0.85;
    }
    to {
      opacity: 1;
      scale: 1;
    }
  }
}

#logs .ui-select:disabled {
  cursor: default;
  opacity: 0.6;
}
#logs .search-box input::placeholder {
  color: var(--theme-section,light-dark(rgb(29 29 31 / 66%), rgb(245 245 247 / 50%)));
}
"###),

    ("overview.css", r###"#page:has(#overview)>h1{display:none}
#overview,#ov-embed,#ov-side,#ov-stats{--ov-dim:light-dark(#727273,#9b9b9c);--ov-meta:light-dark(#727273,#858586);--ov-shadow:0 1px 2px #0000000d;color:var(--text);font-size:14px}
#overview .ctrls-bar{display:flex;align-items:center;gap:8px;height:48px;padding:0 8px;position:sticky;top:0;z-index:3;background:color-mix(in srgb,var(--panel) 50%,transparent);backdrop-filter:blur(24px);box-shadow:var(--ov-shadow)}
#overview .ctrls-bar>svg{width:16px;height:16px;flex:none}
#overview .ctrls-bar span{white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
#ov-name{max-width:40%;padding-right:8px;border-right:1px solid color-mix(in srgb,currentColor 30%,transparent)}
#ov-version{color:var(--ov-dim)}
#ov-api{font-weight:500;background:var(--background);border-radius:8px;font-size:10px;line-height:16px;padding:0 7px;white-space:nowrap}
#overview .ctrls-bar button{width:32px;height:32px;flex:none;margin-left:auto;border-radius:50%;background:var(--background);border:none;padding:8px;min-height:0}
#overview button svg,#ov-embed button svg{width:16px;height:16px;display:block;pointer-events:none}
#ov-list,#ov-embed{display:grid;grid-template-columns:minmax(0,1fr);gap:12px;padding:12px}
#ov-embed{padding:0}
.ov-card{container-type:inline-size;background:var(--panel);overflow:hidden;border-radius:12px;box-shadow:var(--ov-shadow)}
#ov-embed .ov-card{box-shadow:none}
.ov-cols{display:grid;grid-template-columns:repeat(3,minmax(0,1fr));gap:12px;padding:16px}
.ov-unit{background:color-mix(in srgb,var(--background) 30%,var(--panel));border-radius:12px;padding:16px;min-width:0;font-size:12px;line-height:16px;color:var(--ov-meta)}
.ov-title{font:inherit;font-weight:600;font-size:12px;line-height:16px;letter-spacing:.6px;color:var(--ov-dim);text-transform:uppercase}
.ov-big{display:flex;gap:6px;align-items:baseline;margin-top:6px;height:36px;font-size:30px;line-height:36px;color:var(--text);font-weight:200}
.ov-big span+span{font-size:14px;line-height:20px;font-weight:400;color:var(--ov-dim)}
.ov-plot{height:56px;margin:10px 0 6px;display:flex;align-items:center;position:relative}
.ov-plot canvas{width:100%;height:56px;touch-action:pan-y}
.ov-unit:not([data-missing]) .ov-plot span,.ov-unit[data-missing] canvas{display:none}
.ov-unit[data-missing] .ov-big{font-size:20px;color:var(--ov-dim)}
@container(max-width:767.99px){.charts-card .ov-cols{grid-template-columns:repeat(2,minmax(0,1fr))}.charts-card .ov-unit:last-child{grid-column:1/-1}}
@media(max-width:768px){#overview .ctrls-bar{background:var(--panel)}}
.ov-cross{position:absolute;top:0;bottom:0;width:1px;pointer-events:none;background:var(--theme-meta)}
.ov-hint{position:fixed;pointer-events:none;z-index:100;white-space:pre-line;background:var(--panel);color:var(--text);font-size:12px;line-height:17px;border:1px solid #8885;border-radius:8px;box-shadow:0 6px 24px #0002;padding:8px}
#page:has(#overview){padding:0 0 var(--dock,0px);border:0;background:var(--background)}
.network-card .ov-cols{grid-template-columns:repeat(2,minmax(0,1fr))}
.network-card .ov-unit{color:var(--text)}
.ov-head{display:flex;align-items:center;gap:4px;height:24px}
.ov-head span{margin-right:auto}
.ov-head button,#ov-dialog header button{display:grid;place-items:center;border:0;border-radius:50%;background:none;width:24px;height:24px;min-height:0;padding:0}
#overview .ov-head button svg,#ov-embed .ov-head button svg{width:14px;height:14px}
.ov-head button:hover,#ov-dialog header button:hover{background:color-mix(in srgb,currentColor 10%,transparent)}
#ov-ping:disabled{color:color-mix(in srgb,var(--text) 20%,transparent)}
#ov-ping:disabled,#ov-refresh[data-busy]{animation:ov-blink 2s cubic-bezier(.4,0,.6,1) infinite}
@keyframes ov-blink{50%{opacity:.5}}
@media(prefers-reduced-motion:reduce){#ov-ping:disabled,#ov-refresh[data-busy]{animation:none;opacity:.5}}
#ov-sites{display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:16px;margin-top:8px;--fast:light-dark(#2a7d57,#55a57d);--mid:light-dark(#ac5900,#ffc504);--slow:light-dark(#ca384a,#f4606c)}
.ov-bars{display:flex;height:32px;gap:2px;align-items:end}
.ov-bars span{flex:none;width:56px;align-self:center;margin-right:4px;opacity:.7}
.ov-bars i{flex:1;border-radius:1px;background:currentColor;transition:height .3s cubic-bezier(.4,0,.2,1),opacity .3s}
.ov-bars i:hover{opacity:.8}
.ov-bars i.fast{background:#55a57d}
.ov-bars i.mid{background:light-dark(#e99622,#ffc504)}
.ov-bars i.slow{background:light-dark(#d74554,#f4606c)}
.ov-bars i.fail{background:#f4606c66}
.ov-bars i.empty{opacity:.1}
.ov-avg{display:flex;flex-wrap:wrap;gap:0 16px;margin-top:2px;color:light-dark(#727273,#828283);font-size:11px;line-height:16.5px}
.ov-avg span{white-space:nowrap}
.ov-avg b{font-weight:400;color:var(--text);margin-left:1px}
.ov-avg .fast{color:var(--fast)}.ov-avg .mid{color:var(--mid)}.ov-avg .slow{color:var(--slow)}.ov-avg .empty{opacity:.3}
.ov-address{margin-top:15.53px}
.ov-address+.ov-address{margin-top:12px;border-top:1px solid color-mix(in srgb,currentColor 5%,transparent);padding-top:12px}
:is(#overview,#ov-embed) .ov-address .ui-select{display:block;font-size:11px;line-height:16.5px;height:24px;min-height:0;padding:0 28px 0 12px;border-radius:10px;width:auto;min-width:0}
.ov-address>div:not(:empty){font-size:14px;line-height:20px;margin-top:4px;overflow-wrap:anywhere}
.ov-address small{font-size:12px;line-height:16px;color:var(--ov-dim)}
@container(min-width:1100px){#ov-sites{margin-top:12px}.ov-avg{margin-top:5.6px}}
@container(max-width:767.99px){.network-card .ov-cols{grid-template-columns:minmax(0,1fr)}}
#ov-dialog{width:min(100%,512px);padding:0}
#ov-dialog header{display:flex;justify-content:space-between;padding:8px 16px;font-size:16px;line-height:24px;font-weight:700;border-bottom:1px solid #8883}
#ov-dialog .dialog-body{display:grid;padding:16px;gap:8px}
#ov-dialog .dialog-body>div{height:48px;display:flex;align-items:center;padding:8px 16px;gap:12px}
#ov-dialog .dialog-body>div:not(:last-child){border-bottom:1px solid #8883}
#ov-dialog label{flex:1;display:flex;justify-content:space-between;align-items:center}
#ov-dialog [data-sort-handle]{cursor:move;touch-action:none;opacity:.5;width:20px}
#ov-dialog [data-dragging]{opacity:.5}
#ov-stats:empty,#ov-side:empty,#ov-foot:empty,#ov-foot[hidden]{display:none}
@media(min-width:769px){
#rail{justify-content:flex-start}
#primary-nav{margin-bottom:auto;flex:none}
#rail-actions{flex:0 1 auto;min-height:0;overflow:hidden auto;scrollbar-width:none;position:relative}
#rail-actions>*{flex:none}
#rail:not([data-expanded]) #rail-actions:has(#ov-stats:not(:empty)){padding-bottom:8px}
#ov-stats{border-radius:10px;background:var(--panel)}
#rail:not([data-expanded]) #ov-stats{width:60px;box-shadow:inset 0 0 0 1px #8882,var(--ov-shadow)}
#rail:not([data-expanded]) #ov-stats>div{display:flex;flex-direction:column;align-items:center;gap:4px;padding:8px 4px;font-size:13px;line-height:13px;font-weight:500;white-space:nowrap;transition:background .15s}
#rail:not([data-expanded]) #ov-stats>div:hover{background:#8881}
#ov-stats>div+div{border-top:1px solid #8882}
#ov-stats svg{width:14px;height:14px;opacity:.7;stroke-width:1.75}
#ov-stats :is(#ov-g1,#ov-g2) svg{height:12px;width:12px;stroke-width:2}
#ov-stats small{font-size:10px;line-height:10px;font-weight:400;letter-spacing:.2px}
#ov-stats small:empty{display:none}
#ov-stats small:last-child{margin-top:2px;color:light-dark(#757576,#848486)}
#rail[data-expanded] #ov-stats{width:100%;background:color-mix(in srgb,var(--background) 70%,var(--panel));padding:16px 14px;display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:16px 12px;font-size:11px;line-height:11px;color:light-dark(#757577,#959596)}
#rail[data-expanded] #ov-stats>div{border:0}
#ov-stats>div>div{white-space:nowrap;overflow:hidden;text-overflow:ellipsis;margin-top:8px;font-size:14px;line-height:14px;color:var(--text)}
#ov-side{width:240px;border-radius:12px;background:var(--panel);box-shadow:var(--ov-shadow);overflow:auto;min-height:0;scrollbar-width:none}
#ov-side>div{height:120px;position:relative;color:light-dark(#606062,#b4b4b6)}
#ov-side>div+div{border-top:1px solid #8883}
#ov-side header{display:flex;align-items:center;gap:10px;padding:8px 32px 2px 12px;font-size:11px;font-weight:500;line-height:16px}
#ov-side header span{font-size:10px;white-space:nowrap}
#ov-side header span:first-child{margin-left:auto}
#ov-side header span:before{content:"";display:inline-block;width:6px;height:6px;border-radius:50%;margin-right:4px;background:var(--color-primary)}
#ov-side header span:first-child:before{background:var(--color-secondary)}
#ov-side button{position:absolute;top:8px;right:12px;width:16px;height:16px;min-height:0;padding:1px;background:none;border:none;opacity:.55;transition:opacity .15s}
@media(hover:hover){#ov-side>div:not(:hover,:has(:focus),[data-paused]) button{opacity:0}}
#ov-side button:hover{opacity:1}
#ov-side .ov-plot{margin:0;height:calc(100% - 26px)}
#ov-side canvas{height:100%}
#ov-side center{line-height:80px}
#ov-foot{display:flex;position:absolute;align-items:center;bottom:14px;left:48px;right:8px;gap:4px;color:var(--ov-dim,light-dark(#777779,#9e9ea0));font-size:14px;line-height:20px}
#ov-foot svg{width:16px;height:16px;flex:none}
#ov-sver{overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
#ov-sapi{font-size:10px;line-height:16px;flex:none;border-radius:8px;background:var(--background);padding:0 7px}
}
@media(max-width:768px){#ov-side{display:none}}
#ov-flow{padding:16px}
.ov-toolbar{display:flex;gap:4px;align-items:center;color:var(--ov-dim);font-size:12px;line-height:16px}
.ov-toolbar .ov-title{margin-right:auto}
.ov-toolbar label{display:flex;align-items:center;gap:8px;white-space:nowrap}
.ov-toolbar button{width:32px;height:32px;min-height:0;border:0;border-radius:10px;padding:8px;background:none;flex:none}
.ov-toolbar button:hover{background:#8882}
#ov-frame{overflow:hidden;position:relative;border-radius:12px;margin-top:16px;height:384px;background:light-dark(#fcfcfd,#141415)}
#ov-sankey{width:100%;height:100%;cursor:default;animation:ov-reveal 1s cubic-bezier(.215,.61,.355,1)}
@keyframes ov-reveal{from{clip-path:inset(0 100% 0 0)}to{clip-path:inset(0)}}
@media(prefers-reduced-motion:reduce){#ov-sankey{animation:none}}
#ov-frame>span{position:absolute;inset:0;display:grid;place-items:center;font-size:16px;opacity:.5;pointer-events:none}
#ov-frame:not([data-empty])>span{display:none}
#ov-frame>div{position:absolute;white-space:pre-line;font-size:14px;line-height:21px;padding:10px;border-radius:4px;background:var(--panel);border:1px solid #8885;pointer-events:none;box-shadow:0 4px 20px #0002}
#ov-flow[data-full]{position:fixed;inset:0;z-index:200;border-radius:0}
#ov-flow[data-full] #ov-frame{height:calc(100dvh - 72px);margin-top:8px;background:none}
@media(max-width:639px){#ov-flow label span{display:none}}
@media(max-width:768px) and (orientation:portrait){#ov-flow[data-full] #ov-frame{width:calc(100dvh - 72px);height:calc(100vw - 32px);transform-origin:top left;transform:translateX(calc(100vw - 32px)) rotate(90deg)}}
#overview input.ui-switch{appearance:none;min-height:0;width:40px;height:24px;margin:0;padding:3px;border-radius:12px;cursor:pointer;flex:none;background:var(--panel);color:inherit;border:1px solid var(--edge)}
#ov-flow .ov-toolbar{height:32px}
.ov-summary{padding:16px}
.ov-summary header,.ov-summary header>div{display:flex;align-items:center;gap:8px;color:var(--ov-dim);font-size:12px;line-height:16px}
.ov-summary header>div:first-child{margin-right:auto}
.ov-summary header button{height:24px;width:24px;padding:5px;background:none;border:none;min-height:0;border-radius:50%}
#overview .ov-summary header button svg{width:14px;height:14px}
.ov-summary header button:hover{background:#8882}
#ov-by-trigger{width:128px}
#ov-period-trigger{width:112px}
#ov-boxes{display:grid;grid-template-columns:repeat(5,minmax(0,1fr));gap:12px;margin-top:16px}
#ov-boxes>div{padding:16px;background:light-dark(#fcfcfd,#141415);border-radius:12px}
#ov-boxes .ov-title{display:block}
#ov-boxes>div>div{font-size:24px;line-height:32px;font-weight:200;margin-top:6px}
#ov-scroll{height:384px;overflow:auto;overflow-anchor:none}
#ov-scroll table{border-collapse:collapse;text-align:left;white-space:nowrap;width:100%;font-size:14px;line-height:20px}
#ov-scroll th{padding:0;position:sticky;top:0;background:var(--panel);color:var(--ov-dim);height:37px}
#ov-scroll th button{display:block;border:none;width:100%;background:none;min-height:0;padding:8px 12px;text-align:left;font:inherit;line-height:21px}
#ov-scroll td{padding:0;border:0;max-width:576px;overflow:hidden;text-overflow:ellipsis}
#ov-scroll .ov-row td{height:36px;padding:8px 12px}
.ov-row[data-alt="0"]{background:light-dark(#f8f8f8,#242426)}
#ov-scroll .ov-row:hover{background:light-dark(#e8e8e8,#333334)}
#ov-reload:disabled{animation:ov-spin 1s linear infinite}
@keyframes ov-spin{to{transform:rotate(360deg)}}
@media(max-width:639px){.ov-summary header{flex-direction:column;align-items:start;gap:12px}.ov-summary header>div{height:32px}.ov-summary header>div:first-child{height:20px}#ov-boxes{grid-template-columns:repeat(2,minmax(0,1fr))}#ov-reload{order:2}}
.earth-card{padding:16px}
.earth-card .ov-toolbar{flex-wrap:wrap}
.earth-tools,.earth-tools>div,.earth-top,.earth-top>div,.earth-legend,#earth-flags,#earth-flags>div{display:flex;align-items:center;gap:4px}
.earth-tools{margin-left:auto}
.earth-tools>div{gap:1px;border-radius:10px;padding:3px;background:#8882}
.earth-tools>div button{width:39px;height:26px;font-size:14px;line-height:20px;padding:0;color:var(--ov-dim);border-radius:8px}
.earth-card:has([data-map="3d"]) #ov-earth-3d,.earth-card:has([data-map="2d"]) #ov-earth-2d{background:var(--color-primary);color:var(--color-primary-content,var(--panel))}
#ov-style-trigger{width:70px;font-size:12px;padding-left:10px}
.earth-card:has([data-map="2d"]) :is(#ov-style-trigger,#ov-earth-spin){display:none}
#ov-earth-labels[data-off]{opacity:.4}
#ov-earth{height:384px;position:relative;border-radius:12px;background:light-dark(#fcfcfd,#141415);overflow:hidden;margin-top:8px;font-size:12px;line-height:16px}
#ov-earth[data-sky]{background:#000}
#ov-earth canvas{position:absolute;inset:0;width:100%;height:100%;touch-action:none;background-size:cover;background-position:center}
.earth-top{position:absolute;top:8px;left:8px;right:8px;gap:6px;flex-wrap:wrap;pointer-events:none}
.earth-top>*{pointer-events:auto}
#ov-ip2-trigger,.earth-top>div,#ov-earth-retry,.earth-legend,#earth-flags>div,#earth-center{border-radius:8px;padding:0 8px;background:color-mix(in srgb,var(--panel) 75%,transparent);backdrop-filter:blur(12px);box-shadow:0 1px 3px #0002}
#ov-ip2-trigger{width:90px;padding-right:22px}
.earth-top>div{height:32px;gap:6px;color:var(--ov-dim);max-width:100%}
.earth-top code{font-size:12px;white-space:nowrap;overflow:hidden;text-overflow:ellipsis;color:var(--text)}
.earth-top button:not(.ui-select){width:24px;height:24px;min-height:0;flex:none;border:0;background:none;padding:5px}
#ov-earth-retry{width:32px;height:32px;padding:8px}
#overview #ov-earth-eye svg{width:14px;height:14px}
#earth-flags{flex-wrap:wrap;max-width:100%}
#earth-flags>div{min-height:32px;padding:4px 8px;gap:6px}
#earth-flags button{width:auto;color:var(--color-primary);padding:0;font-size:11px;font-weight:600}
.earth-links,.earth-legend{position:absolute;bottom:8px;font-size:10px;line-height:15px}
.earth-links{left:8px;color:light-dark(#828283,#909091)}
.earth-links a,#earth-center a{color:inherit;text-decoration:none}
.earth-links a:hover,#earth-center a:hover{text-decoration:underline}
[data-sky] .earth-links{color:#fffa}
.earth-legend{gap:10px;right:8px;padding:6px 8px}
.earth-legend span:before{display:inline-block;content:"";width:8px;height:8px;margin-right:4px;background:white;border-radius:50%;box-shadow:0 0 0 1px #8886}
.earth-legend span:nth-child(2):before{background:#79d8ff}
.earth-legend span:last-child:before{background:#ff9f43}
#earth-center{position:absolute;left:50%;top:50%;transform:translate(-50%,-50%);width:max-content;max-width:min(448px,100% - 32px);padding:16px;font-size:14px;line-height:20px;border-radius:12px;text-align:center}
#earth-center:empty{display:none}
#earth-center p{margin:8px 0 14px}
#earth-center button{border:0;border-radius:10px;font-size:14px;background:var(--color-primary);color:var(--color-primary-content,var(--panel));padding:6px 12px;min-height:32px}
#earth-center progress{display:block;margin:8px 0;height:8px;width:100%}
#earth-center .error{color:light-dark(#ca384a,#f4606c)}
#earth-center .warn{color:light-dark(#ac5900,#ffc504)}
#earth-tip{position:absolute;white-space:pre-line;pointer-events:none;min-width:160px;max-width:calc(100% - 16px);overflow-wrap:anywhere;padding:8px;border-radius:8px;background:var(--panel);border:1px solid var(--edge);box-shadow:0 8px 30px #0002}
.earth-wheel{display:grid;place-items:center;position:absolute;inset:0;pointer-events:none;opacity:0;transition:opacity .3s;background:#0007;color:white;font-size:16px}
[data-hint] .earth-wheel{opacity:1}
.earth-card[data-full]{position:fixed;inset:0;z-index:200;border-radius:0;display:flex;flex-direction:column}
.earth-card[data-full] #ov-earth{flex:1}
@container(max-width:270px){.earth-tools{gap:2px}}
.earth-names{position:absolute;inset:0;pointer-events:none}
.earth-names span{position:absolute;top:0;left:0;white-space:nowrap;line-height:10px;font-size:10px;font-weight:600;padding:4px 6px;border-radius:6px;backdrop-filter:blur(8px);box-shadow:0 1px 2px #0001;background:color-mix(in srgb,var(--panel) 80%,transparent)}

/* ===== 概览和设置页 · 返修样式合并（113，对 322bf1b9）· 47～86 =====
   整块贴在 app-rust/b/web/overview.css 最后面，只贴这一处。它最后加载，贴 controls.css 会被盖住。
   47～50 设置页几处小补；51～63 流量、网络、页顶、卡片设置、内嵌、侧栏；71～86 拓扑、连接统计、地球。 */

/* 47 “概览”分组：内嵌的卡和“分离概览页”之间不画线，这一行高 48，同原版 */
#settings article #ov-embed+.st-row{border-top:0;min-height:48px}
/* 48 检测中藏起来的“重试”不把弹窗撑高 4 像素 */
.be-card #be-state:not(:empty,:has(*))~[data-action=be-retry]{margin-block:-2px}
/* 49 桌面切换提示里的灰字，深色同原版；浅色不变 */
@media(min-width:769px){
 #ui-messages :is(.switch-title,.switch-address),#ui-messages [data-key=switch] .switch-state small{color:light-dark(var(--theme-meta),color-mix(in srgb,var(--text) 50%,transparent))}
 #ui-messages .switch-state .switch-version{color:light-dark(var(--theme-meta),color-mix(in srgb,var(--text) 60%,transparent))}
}
/* 50 有背景图时，连接按来源分组的卡片，“源IP”那行小字跟第 41 段同一种灰 */
[data-wall] #connections[data-layout=card] .cn-group small{color:var(--wall-sub)}

/* 51 灰字和延迟颜色跟着主题走（定稿 §3.3～§3.5）。只给流量卡、网络卡、侧栏 */
:root{--ov-g:62%}[data-theme='dark'],[data-theme='dark-daisyui5']{--ov-g:49%}[data-theme='light-neutral'],[data-theme='light-monet']{--ov-g:66%}[data-theme='dark-neutral']{--ov-g:54%}[data-theme='halloween']{--ov-g:58%}[data-theme='forest']{--ov-g:60%}[data-theme='dracula']{--ov-g:51%}[data-theme='night']{--ov-g:59%}[data-theme='dim']{--ov-g:69%}[data-theme='nord']{--ov-g:71%}[data-theme='sunset']{--ov-g:68%}[data-theme='abyss']{--ov-g:55%}[data-theme='cupcake']{--ov-g:63%}[data-theme='dark-monet']{--ov-g:75%}
:root,[data-theme='cupcake']{--ov-t:61%}[data-theme='dark']{--ov-t:48%}[data-theme='light-neutral']{--ov-t:65%}[data-theme='dark-neutral']{--ov-t:54%}[data-theme='halloween']{--ov-t:58%}[data-theme='forest'],[data-theme='night']{--ov-t:59%}[data-theme='dracula']{--ov-t:51%}[data-theme='dim']{--ov-t:69%}[data-theme='nord']{--ov-t:70%}[data-theme='sunset']{--ov-t:68%}[data-theme='abyss']{--ov-t:55%}[data-theme='dark-daisyui5']{--ov-t:49%}[data-theme='light-monet']{--ov-t:64%}[data-theme='dark-monet']{--ov-t:75%}
.charts-card,.network-card,#ov-stats,#ov-foot{
 --ov-dim:color-mix(in oklab,var(--text) max(60%,var(--ov-g)),transparent);--ov-meta:color-mix(in oklab,var(--text) max(50%,var(--ov-g)),transparent)}
.ov-avg{color:color-mix(in oklab,var(--text) max(40%,var(--ov-g)),transparent)}
#ov-sites{--fast:var(--theme-tone0,light-dark(#2a7d57,#55a57d));--mid:var(--theme-tone1,light-dark(#ac5900,#ffc504));--slow:var(--theme-tone2,light-dark(#ca384a,#f4606c))}

/* 52 页顶：竖线 1×14 在 149，标志 163，版本 183，API 336；字的粗细和颜色；按钮图标用正文色 */
#overview .ctrls-bar span{line-height:20px}
#ov-name{flex:0 .69 auto;min-width:0;border:0;padding-right:14px;background:linear-gradient(currentColor,currentColor) right center/1px 14px no-repeat}
#overview .ctrls-bar>svg{margin-left:5px}
#ov-version{flex:0 1 auto;min-width:0;margin-left:-4px;color:color-mix(in srgb,var(--text) 60%,transparent)}
#ov-api,#ov-sapi{flex:none;font-weight:400;padding:0 8px;color:color-mix(in srgb,var(--text) 70%,transparent)}
#ov-api{margin-left:-4px}
#overview .ctrls-bar button,.ov-head button,#ov-dialog header button{color:inherit}

/* 53 流量卡：后端不给流量时，“不可用”高 28、不加细，说明字 45% */
.ov-unit[data-missing] .ov-big{height:28px;line-height:28px;font-weight:400;color:var(--ov-meta)}
.ov-unit[data-missing] .ov-big span+span{display:none}
.ov-unit[data-missing] .ov-plot span{color:color-mix(in srgb,var(--text) 45%,transparent)}

/* 54 网络卡：第一组往上 1.76，没查过时也留 4；下拉不加底色；min 和数字间隔 4（悬停底色在 71 段） */
.ov-address{display:flow-root;margin-top:13.77px}
.ov-address+.ov-address{padding-top:13.77px}
.ov-address>div,.ov-address>div:not(:empty){margin-top:4px}
:is(#overview,#ov-embed) .ov-address .ui-select:not(:focus,[aria-expanded=true]){background:transparent;border-color:color-mix(in srgb,var(--text) 8%,transparent)}
.ov-avg b{margin-left:.8px}

/* 55 卡片设置：每行只画一条线，行高 48，叉离右边 8，下面留 24，手机加安全区 */
#ov-dialog header{padding:8px 8px 8px 16px;border-bottom-color:color-mix(in srgb,var(--text) 10%,transparent)}
#ov-dialog .dialog-body{padding:16px 16px 24px}
#ov-dialog .dialog-body>div{border-top:0;min-height:0}
#ov-dialog .dialog-body>div:not(:last-of-type){border-bottom-color:color-mix(in srgb,var(--text) 8%,transparent)}
#ov-dialog [data-sort-handle]{flex:none;display:block;width:20px;height:20px}
#ov-dialog [data-sort-handle] svg{display:block;width:20px;height:20px}
#ov-dialog label{line-height:20px}
#ov-dialog input.ui-switch{margin-left:auto}
@media(max-width:768px){#ov-dialog .dialog-body{padding-bottom:calc(24px + env(safe-area-inset-bottom))}}

/* 56 曲线的竖线和提示框（和 要改代码.md 第 1 条一起上） */
.ov-cross{z-index:2;bottom:auto;background:repeating-linear-gradient(to top,#b7b9be 0 4px,transparent 4px 6px)}
.ov-hint{position:absolute;z-index:3;box-sizing:border-box;white-space:nowrap;padding:0 5px;border:1px solid light-dark(#ffffffb3,#1d1d1fb3);border-radius:4px;background:light-dark(#ffffffb3,#1d1d1fb3);color:light-dark(#1d1d1f,#f5f5f7);font-size:11px;font-weight:400;line-height:17px;box-shadow:1px 2px 10px #0003;transition:left .4s cubic-bezier(.23,1,.32,1),top .4s cubic-bezier(.23,1,.32,1),opacity .2s}
.ov-hint.gone{opacity:0}
.ov-hint div{display:flex;align-items:center;margin:8px 0}
.ov-hint i{width:16px;height:16px;margin-right:4px;border-radius:50%;flex:none;background:light-dark(#1d1d1f99,#f5f5f799)}
.ov-hint i[data-series="0"]{background:light-dark(#51688bbf,#94a3b8c7)}
#ov-side .ov-hint{padding:0 3px;border-radius:8px}
#ov-side .ov-hint i{width:16px;height:16px}
#ov-side .ov-cross{width:1px}
@media(prefers-reduced-motion:reduce){.ov-hint{transition:none}}

/* 57 设置里嵌着的两张：IP 不换行，行高和间距同原版，下面留 12（那条线由 47 去掉） */
#settings #ov-embed{margin-bottom:12px}
#settings #ov-embed small{display:inline;margin:0;font-size:12px;line-height:16px}
#settings #ov-embed .ov-avg{line-height:15.714px}
#settings #ov-embed .ov-address{margin-top:12px}
#settings #ov-embed .ov-address+.ov-address{padding-top:12px}

@media(min-width:769px){
/* 58 侧栏收起的统计：数字 88%，线和描边 8%，“—”45% */
#rail:not([data-expanded]) #ov-stats{color:color-mix(in srgb,var(--text) 88%,transparent);box-shadow:inset 0 0 0 1px color-mix(in srgb,var(--text) 8%,transparent),var(--ov-shadow)}
#rail:not([data-expanded]) #ov-stats>div:hover{background:color-mix(in srgb,var(--text) 4%,transparent)}
#ov-stats>div+div{border-top-color:color-mix(in srgb,var(--text) 8%,transparent)}
#ov-stats svg{color:var(--text)}
#ov-stats small:last-child{letter-spacing:0;color:color-mix(in srgb,var(--text) var(--ov-t),transparent)}
#ov-stats :is(#ov-g1,#ov-g2):has(small:nth-of-type(1):empty) span{color:color-mix(in srgb,var(--text) 45%,transparent)}

/* 58 补：提示框接进侧栏后（Rust O12、P1、V1），不要被统计格的样式改掉 */
#ov-stats [data-tip]>*{pointer-events:none}
#rail #ov-stats #ui-tip:not(#a){white-space:normal;display:block;overflow:visible;margin:0;padding:5px 9px;border:0;font-size:14px;line-height:1.4;font-weight:400;color:var(--color-neutral-content,#f5f5f7)}

/* 59 侧栏展开的统计和后端按钮：数值 85%，“不可用”45%，卡片阴影，名字和箭头的位置 */
#rail[data-expanded] #rail-actions{box-shadow:0 1px 2px #0000000d}
#rail[data-expanded] #ov-stats{background:light-dark(color-mix(in srgb,var(--background) 45%,var(--panel)),color-mix(in srgb,var(--background) 80%,var(--panel)))}
#rail[data-expanded] #ov-stats,#ov-foot{color:color-mix(in srgb,var(--text) 60%,transparent)}
#ov-stats>div>div{color:color-mix(in srgb,var(--text) 85%,transparent)}
#ov-stats>div>div:is([title],[data-tip]){color:color-mix(in srgb,var(--text) 45%,transparent)}
/* 标志、版本这一行跟着内容滚，不再浮在统计上面 */
#rail[data-expanded] #ov-foot{position:static;order:1;align-self:stretch;margin:-34px 0 6px 40px}
#rail[data-expanded] #backend-toggle{gap:6px;line-height:20px}
#rail[data-expanded] #backend-toggle i:last-child{width:16px;height:16px;opacity:.5}
#rail[data-expanded] #backend-toggle i:last-child svg{display:block;opacity:1}

/* 60 侧栏展开的小图表：图例的颜色、粗细、位置，暂停按钮 14，“不可用” */
#ov-side>div{color:color-mix(in srgb,var(--text) 70%,transparent)}
#ov-side>div+div{border-top-color:color-mix(in srgb,var(--text) 8%,transparent)}
#ov-side header{padding-right:36px}
#ov-side header span{font-weight:400}
#ov-side header span:before,#ov-side header span:first-child:before{vertical-align:1px;background:light-dark(#1d1d1f99,#f5f5f799)}
#ov-side header span:first-child:before{background:light-dark(#51688bbf,#94a3b8c7)}
#ov-side button{padding:1px;opacity:1;color:color-mix(in srgb,var(--text) 45%,transparent);transition:opacity .15s,color .15s}
#ov-side button:hover{color:var(--text)}
#ov-side button svg{display:block;width:14px;height:14px}
@media(hover:hover){#ov-side>div:not(:hover,[data-paused]):has(button:focus:not(:focus-visible)) button{opacity:0}}
#ov-side center{height:94px;font-size:12px;line-height:94px;color:color-mix(in srgb,var(--text) 45%,transparent)}

/* 61 侧栏里弹出的后端下拉：贴着后端按钮往上开，圆点不变淡。“后端”设置页上它跟着按钮定位，不动 */
#app:not(:has(.st-backend))>#rail:not([data-expanded])~#backend-menu{left:20px;bottom:92px;max-height:calc(100dvh - 100px)!important}
#app:not(:has(.st-backend))>#rail[data-expanded]~#backend-menu{bottom:92px;max-height:calc(100dvh - 100px)!important}
#backend-menu{line-height:20px}
#backend-menu .be-dot{opacity:1}
}

/* 62 有背景图：页顶条不减半，小块不再叠厚，卡片后面的图模糊 */
/* 小块、拓扑图框、数字块、地球画面共用：用不随背景图变的底色混 30%（原 62、72、74、79） */
.ov-unit,#ov-frame,#ov-boxes>div,#ov-earth:not([data-sky]){background:color-mix(in srgb,var(--color-base-200) 30%,transparent)}
[data-wall] #overview .ctrls-bar{background:var(--panel)}
[data-wall] #overview .ov-card:not([data-full]){backdrop-filter:blur(var(--wall-blur))} /* 五张卡片（原 62、71） */
[data-wall] :is(#overview,#ov-embed) .ov-address .ui-select:not(#a){background:var(--panel)}

/* 63 窗口矮：先压小图表，压没了再滚下面的统计；导航和统计之间收起时多留 8、展开时多留 4，同原版 */
@media(min-width:769px){
#rail[data-expanded] #ov-side{flex-shrink:9999}
#rail[data-expanded] #primary-nav{padding-bottom:4px}
#rail:not([data-expanded]):has(#ov-stats:not(:empty)) #primary-nav{padding-bottom:8px}
}

/* 71 三张卡共用：灰字、按钮图标、下拉的字、开关；有背景图时的模糊在 62 段 */
#ov-flow,.history-card,.earth-card{--ov-dim:color-mix(in srgb,var(--text) 60%,transparent)}
#overview :where(#ov-flow,.history-card,.earth-card) button{color:var(--text)}
#overview :is(.ov-summary,.earth-card) .ui-select{color:var(--text)}
:is(.ov-head,#overview .ov-toolbar,#overview .earth-tools,#overview .ov-summary header div)>button:not(.ui-select):hover{background:light-dark(color-mix(in srgb,var(--text) 13%,transparent),#000)} /* 五张卡片的图标按钮（原 54、71） */
@media(hover:none){:is(.ov-head,#overview .ov-toolbar,#overview .earth-tools,#overview .ov-summary header div)>button:not(.ui-select):hover{background:none}}
#overview .ov-toolbar input.ui-switch{color:var(--text)}

/* 72 拓扑：提示框同原版（图框的底在 62 段） */
#ov-frame>div{color:light-dark(#1d1d1f,#f5f5f7);background:light-dark(#ffffffb3,#1d1d1fb3);border-color:light-dark(#1d1d1f4d,#f5f5f74d);box-shadow:1px 2px 10px #0003}
#ov-frame>span{line-height:24px}

/* 73 拓扑、地球全屏：没有影子；有背景图时直接露出背景图，图框一层半透明的底，后面的页面和侧栏藏起来 */
#overview :is(#ov-flow,.earth-card)[data-full]{box-shadow:none}
[data-wall] #overview :is(#ov-flow,.earth-card)[data-full]{background:none}
[data-wall] #ov-flow[data-full] #ov-frame{background:var(--panel);backdrop-filter:blur(var(--wall-blur))}
[data-wall] #app:has(.ov-card[data-full]) :is(#rail,#primary-nav,.ctrls-bar,.ov-card:not([data-full])){visibility:hidden}

/* 74 连接统计：标题行、问号、手机上的间距 */
#overview .ov-summary header #ov-help{width:14px;padding:0;color:inherit}
#overview .ov-summary header #ov-help:hover{background:none}
@media(max-width:639px){#overview .ov-summary header{gap:8px}#overview .ov-summary header>div:first-child{height:24px}}

/* 75 连接统计的表：表头灰字、没有横线；隔行底色跟主题和背景图走 */
#ov-scroll :is(th,td){border:0}
#overview #ov-scroll th button{color:var(--ov-dim)}
.ov-row[data-alt="0"]{background:color-mix(in srgb,var(--text) 3%,transparent)}
#overview #ov-scroll .ov-row:hover{background:color-mix(in srgb,var(--text) 10%,transparent)}

/* 76 域名规则在下载时：共用转圈，不是箭头在转 */
#overview #ov-reload:disabled{animation:none;display:grid;place-items:center;padding:0;opacity:1}
#overview #ov-reload:disabled svg{display:none}
#ov-reload:disabled::before,#earth-flags .ui-spin,#earth-center .ui-spin{content:"";box-sizing:border-box;flex:none;width:16px;height:16px;border:2px solid;border-right-color:transparent;border-radius:50%;animation:ov-spin .8s linear infinite}

/* 77 右键复制后的提示：叉不要方块 */
#ov-copy:not(:empty){display:flex;align-items:center;gap:8px}
#overview .history-card #ov-copy button{display:grid;place-items:center;width:24px;height:24px;min-height:0;padding:0;border:0;border-radius:50%;background:none;color:inherit}

/* 78 地球标题行：分段切换的选中块会滑，有背景图时选中块不透 */
.earth-tools>div{position:relative;background:color-mix(in srgb,var(--text) 6%,transparent)}
.earth-tools>div::before{content:"";position:absolute;left:3px;top:3px;width:39px;height:26px;border-radius:8px;background:var(--theme-solid,var(--color-primary));transition:translate .24s cubic-bezier(.32,.72,0,1)}
.earth-card:has([data-map="2d"]) .earth-tools>div::before{translate:40px 0}
#overview .earth-card .earth-tools>div button{position:relative;background:none;color:color-mix(in srgb,var(--text) 55%,transparent)}
#overview .earth-card:has([data-map="3d"]) .earth-tools #ov-earth-3d,#overview .earth-card:has([data-map="2d"]) .earth-tools #ov-earth-2d{font-weight:500;color:var(--color-primary-content,var(--panel))}
@media(prefers-reduced-motion:reduce){.earth-tools>div::before{transition:none}}
#ov-earth-labels[data-off]{opacity:1}
#ov-earth-labels[data-off] svg{opacity:.4}

/* 79 地球：拖动的光标（底在 62 段） */
.earth-overlay{cursor:grab}.earth-overlay:active{cursor:grabbing}

/* 79 补：浮在球上的小框，底不随背景图变薄（本机 IP、提示条、图例 75%，城市名 80%） */
.earth-top>div,#earth-flags>div,.earth-legend{background:color-mix(in srgb,var(--color-base-100) 75%,transparent)}
.earth-names span{background:color-mix(in srgb,var(--color-base-100) 80%,transparent)}

/* 80 地球左上角：网站下拉按字的宽，写得全；重试按钮同原版 */
#overview #ov-ip2-trigger{width:max-content;padding:0 28px 0 12px;border-radius:8px;background:color-mix(in srgb,var(--panel) 75%,transparent)}
#overview #ov-ip2-trigger::after{right:13px}
#overview #ov-style-trigger::after{right:13px}
#overview #ov-earth-retry{border-radius:10px;background:var(--background);box-shadow:none;backdrop-filter:none}

/* 81 来源说明、图例；很窄时各占一半，不互相盖住 */
.earth-links{bottom:7px;line-height:17px;color:color-mix(in srgb,var(--text) 55%,transparent)}
[data-sky] .earth-links{color:#ffffffa6}
.earth-legend{color:color-mix(in srgb,var(--text) 70%,transparent)}
.earth-legend span:before{box-shadow:0 0 0 1px color-mix(in srgb,var(--text) 20%,transparent)}
@container(max-width:300px){.earth-links{max-width:112px;line-height:15px;bottom:8px}.earth-legend{max-width:128px;flex-wrap:wrap;justify-content:flex-end;gap:4px 10px}}

/* 82 地球中间的框：一句话的、下载前、下载中、失败，四种排法同原版 */
#earth-center{padding:12px 16px;background:color-mix(in srgb,var(--color-base-100) 85%,transparent);box-shadow:0 20px 25px -5px #0000001a,0 8px 10px -6px #0000001a}
#earth-center strong{font-weight:600}
#overview .earth-card #earth-center button{color:var(--color-primary-content,var(--panel));height:32px;min-height:0;padding:0 12px;font-weight:600;line-height:20px;cursor:pointer}
#earth-center:has(p,progress,.error){padding:16px;background:color-mix(in srgb,var(--color-base-100) 90%,transparent)}
#earth-center:has(p){text-align:left}
#earth-center p{margin:6px 0 12px;color:color-mix(in srgb,var(--text) 70%,transparent)}
#earth-center p+.warn{margin-top:-6px;font-size:12px;line-height:16px}
#earth-center:has(p) a{margin-left:4px;font-size:12px;text-decoration:underline}
#earth-center:has(progress){display:grid;grid-template-columns:1fr auto;align-items:center;gap:0 12px;width:min(320px,100% - 32px);box-sizing:border-box;text-align:left}
#earth-center small{font-size:12px;line-height:16px;color:color-mix(in srgb,var(--text) 60%,transparent)}
#earth-center progress{grid-column:1/-1;margin:12px 0 5px;appearance:none;border:0;border-radius:10px;overflow:hidden;background:color-mix(in srgb,var(--color-primary) 20%,transparent)}
#earth-center progress::-webkit-progress-bar{background:none}
#earth-center progress::-webkit-progress-value{border-radius:10px;background:var(--color-primary)}
#earth-center progress::-moz-progress-bar{border-radius:10px;background:var(--color-primary)}
#overview .earth-card #earth-center:has(progress) button{justify-self:start;margin-top:8px;background:none;color:var(--text)}
#earth-center .error{display:block;color:var(--color-error,light-dark(#ff3b30,#ff453a))}
#overview .earth-card #earth-center .error~button{margin-top:12px;background:var(--background);color:var(--text)}
@media(hover:hover){#overview .earth-card #earth-center:has(progress) button:hover,#overview .earth-card #earth-center .error~button:hover{background:color-mix(in srgb,var(--text) 10%,transparent)}}

/* 83 点上的提示框（排法配合 要改代码.md C9） */
#overview #earth-tip{position:fixed;inset:auto;margin:0;max-width:min(272px,100vw - 16px);box-sizing:border-box;color:var(--text);font-size:12px;line-height:16px;border-color:var(--color-base-300,var(--edge));background:var(--color-base-100,var(--panel));box-shadow:0 20px 25px -5px #0000001a,0 8px 10px -6px #0000001a}
#earth-tip strong{display:block;font-weight:600}
#earth-tip p{margin:4px 0 0;color:color-mix(in srgb,var(--text) 65%,transparent)}
#earth-tip small{font-size:12px;color:color-mix(in srgb,var(--text) 55%,transparent)}
#earth-tip>div{margin-top:8px;padding-top:6px;border-top:1px solid var(--color-base-300,var(--edge))}
#earth-tip>div>small{display:block;margin-bottom:4px}
#earth-tip>div>div{display:flex;justify-content:space-between;gap:12px;line-height:20px}
#earth-tip code{min-width:0;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;font-size:12px}
#earth-tip div small{flex:none}

/* 84 滚轮提示 */
.earth-wheel{background:#00000073;font-size:14px;line-height:20px;font-weight:500}

/* 85 地球左上角的提示条（配合 要改代码.md D1）：图标 16，重试 24 圆 */
#earth-flags .bad{width:16px;height:16px;flex:none;color:var(--color-error,light-dark(#ff3b30,#ff453a))}
#overview .earth-card #earth-flags button{height:24px;min-height:0;padding:0 8px;border-radius:8px;border:0;background:var(--background);color:inherit;font-size:11px;line-height:16.5px;font-weight:600}
#overview .earth-card #earth-flags button.again{display:grid;place-items:center;width:24px;padding:0;border-radius:50%;background:none}
#overview .earth-card #earth-flags button.again svg{width:14px;height:14px}
@media(hover:hover){#overview .earth-card #earth-flags button:hover{background:color-mix(in srgb,var(--text) 10%,transparent)}}
#earth-center .ui-spin{display:inline-block;vertical-align:-3px;margin-right:8px}

/* 86 统计表：排序图标、空表（配合 要改代码.md R5、R6） */
#overview #ov-scroll th button{display:flex;align-items:center;gap:4px}
#overview #ov-scroll th svg{width:16px;height:16px}
#ov-scroll th span:empty{display:none}
#ov-scroll .ov-none td{height:360px;color:color-mix(in srgb,var(--text) 50%,transparent)}
#ov-scroll .ov-none div{display:flex;flex-direction:column;align-items:center;justify-content:center;gap:12px;font-size:16px;line-height:24px}
#ov-scroll .ov-none svg{width:40px;height:40px;opacity:.6}
/* 87 卡片设置弹窗：宽不到 768 时占满整宽，同原版和别页的弹窗（原来最宽 512，横屏手机上贴在左边） */
@media(max-width:767.98px){#ov-dialog{width:100%}}
/* 88 概览里的提示框按文字自己的换行断开，同原版（统计的问号：“记录开始时间”另起一行，日期不会断在中间） */
#overview #ui-tip{white-space:pre-line}
/* 89 延迟卡：行距从卡片宽 1132 起才加大，同原版（原来从 1100 起，窗口 1196～1227 时每行多 4） */
@container(min-width:1100px) and (max-width:1130.99px){#ov-sites{margin-top:8px}.ov-avg{margin-top:2px}}
/* 断网：圆点用原版“还不知道”的灰。只补两处，其余圆点遇到 data-phase=unknown 本来就是灰的 */
#rail[data-phase=unknown] .phase-dot,#px-back i.unknown{background:color-mix(in srgb,var(--text) 25%,transparent)}
/* 设置页“刷新”按钮 */
#settings #st-refresh{width:32px;padding:0;border-radius:50%}
#settings.wide:has(#st-refresh) #st-customize{margin-right:40px}
#settings.wide #st-refresh{align-self:flex-end;margin-top:-32px}
/* 1 打开时不闪：前 5 秒只留底色，过 5 秒还没好才出“正在加载”和重新加载；出错时立刻显示 */
#recovery:not([data-failure]){background:none}
#recovery:not([data-failure])>*{visibility:hidden;animation:recovery-late 0s 5s forwards}
@keyframes recovery-late{to{visibility:visible}}
/* 2 设置“面板”最下面的声明一行：整行能点 */
#settings a.st-row{display:flex;justify-content:space-between}
#settings a.st-row:hover{background:var(--st-hover)}
#settings a.st-row>svg{opacity:.35}
/* 3 选系统字体或苹方时，连接页几处粗细照原版（MiSans 下看不出） */
#connections .cn-tools .ui-select,#connections .cn-tabs button[aria-pressed=false],.cn-tabs button span{font-weight:400}
#cn-list th{font-weight:700}
"###),

    ("proxies.css", r###"#page:has(#proxies){padding:0;border:0;background:var(--background);overflow:hidden;display:flex;flex-direction:column}
#page:has(#proxies) h1{display:none}
#proxies,#px-main,#px-scroll{min-width:0;min-height:0;height:100%;flex:1;font-size:14px}
#proxies{display:flex}#proxies[data-unselect]{user-select:none;-webkit-user-select:none}
#px-main{container-type:inline-size}#px-top:has(+#px-folders:not([hidden])){background:var(--panel)}#px-scroll{overflow-y:scroll}
#px-top{position:sticky;top:0;z-index:4;background:color-mix(in srgb,var(--panel) 60%,transparent);backdrop-filter:blur(24px);box-shadow:0 1px 2px #0001}
#px-tools,#px-back{display:flex;align-items:center;gap:8px;padding:8px;height:48px}
#px-back{display:none}
:where(#proxies,#cn-proxies) button:not(.ui-select){color:inherit;min-height:0;border:0;padding:0;cursor:pointer;background:none;display:inline-flex;align-items:center;justify-content:center;font:inherit}
#proxies button[hidden],#proxies [hidden]{display:none!important}
#proxies button:focus-visible,.px-node:focus-visible{outline:2px solid var(--color-primary);outline-offset:1px}
#proxies svg,#cn-proxies svg,#ui-messages svg{width:16px;height:16px;flex:none;pointer-events:none}
#px-tools>button{height:32px;width:32px;border-radius:50%;background:var(--background)!important}
#px-tools>button:hover{background:var(--theme-hover,light-dark(#dfdfe0,#000))!important}
#px-search{position:relative;flex:1;margin-right:auto;max-width:320px}
#px-search input{height:32px;min-height:0;width:100%;border-radius:10px;padding:0 28px;font-size:14px}
#px-search button{position:absolute;z-index:2;top:6px;width:20px;height:20px;left:5px;color:var(--text)!important}
#px-search button:last-child{left:auto;right:5px}#px-search button:last-child svg{width:12px;height:12px}#px-search svg{width:14px;height:14px}
#px-list{display:flex;padding:12px 4px 12px 12px;gap:12px}
.px-column{display:flex;flex-direction:column;flex:1;min-width:0;gap:12px}
.px-card{background:var(--panel);border-radius:12px;box-shadow:0 1px 2px #0001;overflow:hidden;color:var(--text);font-size:14px}
.px-head{padding:16px 16px 2px;height:72px;cursor:pointer}
.px-line,.px-second,.px-speed,.px-now,.px-desc,.px-speed>span,.px-path{display:flex;align-items:center;min-width:0}
.px-line{gap:10px;height:28px}.px-line .ui-color-icon{margin-inline-end:0}.px-line>.ui-color-icon:not([data-broken])+.px-title{margin-left:-10px}
.px-head .px-title{font-size:17px;font-weight:400;line-height:24px;white-space:nowrap;flex:none}
#proxies .px-title,#cn-proxies .px-title{font-size:17px;line-height:24px}
.px-meta{font-size:11px;line-height:16.5px;letter-spacing:.55px;flex:0 1 auto;color:var(--theme-meta,light-dark(#757576,#848486));overflow:hidden;white-space:nowrap;text-overflow:ellipsis}
.px-line i{display:flex;color:var(--theme-meta,light-dark(#757576,#848486))}
.px-line i svg,.px-pill svg{width:12px!important;height:12px!important}
.px-second{height:20px;margin-top:6px;gap:8px}
.px-now{gap:4px;flex:1;white-space:nowrap;overflow:hidden;font-size:13px;line-height:20px;mask-image:linear-gradient(to left,transparent,#000 16px)}
.px-now>svg{opacity:.4;width:14px!important;height:14px!important}
.px-now span{display:flex;align-items:center}
.px-now [data-link]:hover{padding:0 4px;margin:0 -4px;border-radius:8px;background:var(--color-base-300);cursor:pointer}
.px-speed{gap:12px;font:inherit;font-size:13px;line-height:16px;font-variant-numeric:tabular-nums;flex:none}
.px-speed>span{align-items:baseline;min-width:72px;justify-content:flex-end;white-space:pre}
.px-speed small,.px-speed .zero{color:var(--theme-speed,light-dark(#757576,#9f9fa1))}
.px-speed small{font-size:10px;line-height:0}
.px-speed svg{align-self:center;width:12px!important;height:12px!important;stroke-width:2;margin-right:4px;color:var(--color-info,light-dark(#5ac8fa,#64d2ff))}
.px-speed .zero svg{opacity:.45}.px-speed span+span svg{color:var(--color-success,light-dark(#34c759,#30d158))}
.px-t0{--tone:var(--theme-tone0,light-dark(#2a7d57,#55a57d));--node:var(--theme-node0,light-dark(#31835d,#55a57d));--block:var(--theme-block0,#55a57d)}
.px-t1{--tone:var(--theme-tone1,light-dark(#ac5900,#ffc504));--node:var(--theme-node1,light-dark(#b35f00,#ffc504));--block:var(--theme-block1,light-dark(#e99622,#ffc504))}
.px-t2{--tone:var(--theme-tone2,light-dark(#ca384a,#f4606c));--node:var(--theme-node2,light-dark(#d13f50,#f4606c));--block:var(--theme-block2,light-dark(#d74554,#f4606c))}
.px-t3{--tone:var(--text);--node:var(--text);--block:color-mix(in srgb,var(--text) 60%,transparent)}
.px-card .px-pill{font-size:12px!important;font-variant-numeric:tabular-nums;height:20px!important;width:40px;flex:none;border-radius:12px!important;color:var(--tone)!important;background:var(--theme-pill,light-dark(#f5f5f7,#111112))!important;transition:color .35s,background .35s}
.px-pill:hover{box-shadow:0 1px 3px #0002}
.px-dots,.px-bar{display:flex;margin:12px 16px 16px;gap:4px;flex-wrap:wrap}
.px-dots i{display:grid;place-items:center;width:12px;height:12px;border-radius:4px;background:var(--block);transition:transform .15s}
.selectable .px-dots i:hover{transform:scale(1.1);cursor:pointer}
.px-dots i.now:before{content:"";border-radius:2px;background:white;width:5px;height:5px}
.px-bar{height:8px;gap:0;border-radius:8px;overflow:hidden;margin:14px 16px 18px}.px-bar i{background:var(--block)}
.px-body{overflow:auto;max-height:432px;margin:8px 16px 0;padding-bottom:16px;scrollbar-width:none;overscroll-behavior:contain}
.px-grid{display:grid;grid-template-columns:repeat(auto-fill,minmax(min(100%,var(--min)),1fr));gap:8px}
.px-node{padding:8px;min-height:60px;display:grid;gap:8px;grid-template-columns:minmax(0,1fr);border-radius:6px;background:var(--background);transition:transform .1s ease-out,background-color .18s,color 0s .09s}
.selectable .px-node{cursor:pointer}.selectable .px-node:hover{background:var(--theme-hover,light-dark(#e8e8eb,#2f2f32));box-shadow:0 1px 2px #0002}
.px-node[aria-checked=true]{background:var(--theme-active,light-dark(#4e535a,#eaeaeb));color:var(--theme-active-text,light-dark(white,#1d1d1f))}
.selectable .px-node[aria-checked=true]:hover{background:var(--color-primary)}
.px-node:active:not(:has(.px-pill:active)){transform:scale(.98)}
.busy .px-node,.busy .px-dots{pointer-events:none;opacity:.65}
.busy .px-node[aria-busy=true]{opacity:1;outline:2px solid color-mix(in srgb,var(--color-primary) 60%,transparent)}
.px-name{line-height:20px;font-size:14px;overflow-wrap:anywhere}.px-name.clip,.px-desc>span{overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
.px-name img{margin-top:-2px}.px-desc{height:16px;font-size:12px;letter-spacing:-.3px;justify-content:space-between}
.px-node[aria-checked=false] .px-desc{color:var(--theme-protocol,light-dark(#6f6f71,#939394))}
.px-node .px-pill{color:var(--node)!important;background:var(--panel)!important}
.tiny .px-node{min-height:48px;padding:4px;gap:4px}.tiny .px-node .px-pill{height:16px!important;width:32px;border-radius:6px!important}
.ui-color-icon{vertical-align:middle;object-fit:contain;flex:none}.ui-color-icon[data-broken]{display:none!important}
.px-card [data-p=filter]{opacity:0;width:28px;height:28px}.px-card:not(.panel):hover [data-p=filter],.px-card [data-p=filter]:focus-visible{opacity:1}
.px-filter{position:relative;max-width:128px;display:flex;align-items:center}.px-filter input{background:none;color:inherit;min-width:0;width:100%;border:0;border-bottom:1px solid var(--theme-divider,light-dark(#d2d2d7,#414145));min-height:0;font-size:12px;padding-right:20px;outline:0;border-radius:0}
.px-card [data-p=hide]{color:var(--color-error,light-dark(#ff3b30,#ff453a))!important}.px-card [data-p=hide].add{color:var(--color-success,light-dark(#34c759,#30d158))!important}
.px-empty{opacity:.6;text-align:center;width:100%;font-size:14px;padding:12px;grid-column:1/-1}
#px-dialogs label{height:49px;display:flex;align-items:center;justify-content:space-between;padding:8px 16px}
#px-dialogs input[type=number]{width:80px;min-height:0;height:32px}#px-reset{width:52px}
#px-dialogs :is([data-open-dialog],[data-settings-link]){width:100%;height:40px;background:var(--background)!important;margin-top:12px}
#px-chain{width:640px}#px-chain .px-path-panel{display:block;padding:0;height:min(70dvh,568px);overflow:auto}
.px-path{padding:12px;gap:0;white-space:nowrap;overflow-x:auto}
.px-path button{height:26px!important;padding:0 6px!important;border-radius:6px!important}.px-path [aria-pressed=true]{background:var(--background)!important}
.px-path span{color:var(--tone);font-size:12px}.px-path>svg{opacity:.35}.px-card.panel{box-shadow:none}.panel .px-head{cursor:default}.panel .px-body{max-height:none}
#px-mobile{position:fixed;margin:0 12px;inset:auto 0;width:calc(100vw - 24px);max-width:none;border:none;border-radius:12px;padding:0;background:var(--panel);color:var(--text)}
#px-mobile[open]{clip-path:inset(0 0 0 0 round 12px);transition:clip-path .26s cubic-bezier(0,0,.2,1)}
#px-mobile::backdrop{background:#0006;transition:background-color .26s}
#px-mobile .px-body{max-height:432px;margin:0 8px 8px;padding-bottom:0}
@media (min-width:769px) and (max-width:1023px){#proxies .px-title{font-size:16px}}
@media (max-width:768px){
#px-scroll{scrollbar-width:none}#px-list{padding:12px}
#px-top{background:var(--panel)}
.px-head{height:88px;padding:8px;position:relative;display:flex;flex-direction:column;justify-content:space-between}
.px-line{display:flex;flex-wrap:wrap;height:auto;gap:0 4px}
.px-line>.ui-color-icon{position:absolute;top:8px;right:8px}.px-line>.ui-color-icon:not([data-broken])+.px-title{margin-left:0}
.px-line .px-title{display:block!important;width:100%;text-align:left;overflow:hidden;text-overflow:ellipsis;margin-bottom:6px}
.px-line:has(>.ui-color-icon:not([data-broken])){padding-right:40px}
.px-second{margin:0;width:100%}.px-now{font-size:12px}.px-speed>span{min-width:0}.px-speed{gap:4px}
}
@container(max-width:720px){#px-search{max-width:none}}
@media(max-width:768px){@container(max-width:720px){
#px-back{display:flex;height:40px;padding-bottom:0;justify-content:space-between;font-size:12px}
#px-back button,#px-back>span{display:flex;align-items:center;gap:6px;color:inherit;overflow:hidden;white-space:nowrap}
#px-back button{background:color-mix(in srgb,var(--background) 80%,transparent);height:32px;min-height:0;min-width:0;flex:none;border:0;border-radius:10px;padding:0 10px;max-width:60%;font:inherit;font-weight:500;text-align:left;cursor:pointer}#px-back button>span{min-width:0;overflow:hidden;text-overflow:ellipsis}#px-back button svg{width:14px;height:14px;flex:none;opacity:.5}#px-back button:focus-visible{outline:2px solid;outline-offset:2px}#px-back>span{min-width:0;gap:4px}#px-back>span>b{min-width:0;overflow:hidden;text-overflow:ellipsis;font-weight:inherit;color:color-mix(in srgb,var(--text) 60%,transparent)}#px-back>span :is(svg,small){flex:none}
#px-back i{height:8px;width:8px;flex:none;background:#ff453a;border-radius:50%}#px-back i.online{background:var(--color-backend-online,#6ea68e)}#px-back small{background:var(--background);border-radius:8px;padding:0 8px;line-height:16px;color:color-mix(in srgb,var(--text) 70%,transparent)}
}}
.ui-tip{white-space:pre-line}.ui-tip span{color:var(--block)}.ui-tip span.px-t1{color:var(--theme-tip-yellow,light-dark(#f7a235,#ffc504))}
@keyframes ui-delay{from{opacity:0;visibility:hidden}to{opacity:1;visibility:visible}}
.ui-spin,.ui-dots{display:inline-flex;width:16px;height:16px;align-items:center;justify-content:center;gap:2px}
.ui-spin{border:2px solid currentColor;border-top-color:transparent;border-radius:50%;animation:ui-rotate .8s linear infinite}
.ui-dots b{width:3px;height:3px;border-radius:50%;background:currentColor;animation:ui-bounce 1.05s infinite}
.ui-dots b:nth-child(2){animation-delay:.1s}.ui-dots b:last-child{animation-delay:.2s}
@keyframes ui-rotate{to{transform:rotate(360deg)}}@keyframes ui-bounce{30%{transform:translateY(-4px)}}
@property --value{syntax:"<integer>";inherits:false;initial-value:0}
.ui-number{transition:--value 1s ease-out;font-size:0;counter-reset:delay var(--value)}
.ui-number:after{content:counter(delay);font-size:12px}
#ui-messages{position:fixed;inset:44px 16px auto auto;width:384px;max-width:calc(100vw - 32px);border:0;background:none;color:var(--text);margin:0;padding:0;pointer-events:none;overflow:visible}
#ui-messages>div{--accent:var(--color-info,#5ac8fa);display:flex;align-items:center;gap:10px;pointer-events:auto;border-radius:12px;overflow:hidden;position:relative;border:1px solid #8883;box-shadow:0 6px 24px #0002;background:var(--panel);padding:12px 12px 12px 20px;font-size:14px;line-height:1.4;white-space:pre-line;margin-bottom:10px;animation:ui-content .22s}
#ui-messages .ok{--accent:var(--color-success,#34c759)}#ui-messages .failure{--accent:var(--color-error,#ff453a)}#ui-messages .warn{--accent:var(--color-warning,#ff9500)}
#ui-messages>div:not(.info):after{content:"";position:absolute;inset:auto 0 0;height:2px;background:var(--accent);transform-origin:left;animation:ui-countdown 3s linear forwards}
#ui-messages>div:hover:after{animation-play-state:paused!important}
@keyframes ui-countdown{to{transform:scaleX(0)}}
#ui-messages i,#ui-messages button{display:grid;place-items:center;width:28px;height:28px;border:0;min-height:0;padding:0;border-radius:8px;background:color-mix(in srgb,var(--accent) 12%,transparent);color:var(--accent)}
#ui-messages button{color:inherit;cursor:pointer;background:none;margin-left:auto;align-self:flex-start}
@media(max-width:768px){#ui-messages{inset:calc(12px + env(safe-area-inset-top)) 12px auto 12px;width:auto;max-width:none}}
@media(prefers-reduced-motion:reduce){.ui-number,.ui-dots b,.ui-spin,#px-mobile[open],.px-node{animation:none;transition:none}}
#px-folders,#px-side{border-radius:12px;background:var(--panel);box-shadow:0 1px 3px #0002}
#px-folders{position:sticky;top:47px;z-index:3;margin:12px 12px 0;padding:4px;display:flex;align-items:center;height:40px;transition:margin .3s,padding .3s,border-radius .3s}
#px-folders[data-stuck]{margin-inline:0;border-radius:0;padding:8px 16px 6px;height:46px}
#px-folders>div{display:flex;gap:4px;overflow:auto;scrollbar-width:none;flex:1}
#proxies #px-folders button{white-space:nowrap;gap:8px;padding:4px 8px;height:28px;border-radius:8px;transition:background .15s}
#px-folders small,.pf-row small,.pf-editor small{font-size:12px;color:var(--theme-count,light-dark(#747475,#9c9c9e))}
#proxies #px-folders>button{width:40px;height:32px;border-radius:10px}
#proxies #px-folders button:hover,.pf-row:hover,.pf-names label:hover{background:var(--background)}
#proxies #px-folders [aria-pressed=true]{background:color-mix(in srgb,var(--color-primary) 15%,transparent);color:var(--theme-selected-ink,var(--color-primary))}
#px-folders [aria-pressed=true] small{color:inherit}
#px-side{width:320px;margin:12px;display:flex;flex-direction:column;overflow:hidden}
#px-side header,.pf-row,#proxies section footer,.pf-editor>div:not(.pf-names){display:flex;gap:8px;align-items:center}
#px-side header{padding:10px 12px;border-bottom:1px solid var(--border)}
#px-side strong,.pf-row span,#proxies section input:not([type=checkbox]){flex:1;min-width:0}
#px-side section,#px-manager section{display:flex;flex-direction:column;flex:1;min-height:0}
#px-manager .dialog-body{padding:0}
#px-manager section{align-items:stretch;padding:0;gap:0}
#proxies section [data-sort-scroll]{padding:8px;overflow:auto;flex:1}
.pf-row{height:36px;padding:6px;border-radius:6px;margin-bottom:4px}
.pf-row span{overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
.pf-row i{display:flex;opacity:.4}
#proxies :is(#px-side,#px-manager) button:not(.ui-select,[data-p=rule],[data-p=new]){width:24px;height:24px;border-radius:50%}
#proxies section footer{padding:8px 12px;border-top:1px solid var(--border)}
#proxies section footer button[data-p=new]{background:var(--color-primary);color:var(--color-primary-content,var(--panel));width:40px;height:32px;border-radius:9px}
#proxies section input.ui-input{height:32px;padding:0 8px}
#proxies section button:disabled{opacity:.4}
.pf-editor{display:flex;flex-direction:column;overflow:auto;padding:12px;gap:6px}
.pf-editor>*{flex:none}
.pf-editor small{margin-top:6px}
#proxies .pf-editor [data-p=delete]{color:var(--color-error,light-dark(#ff3b30,#ff453a))}
#proxies .pf-editor button[data-p=rule]{width:auto;align-self:flex-start;font-size:11px;gap:4px}
.pf-rule,.pf-names{border:1px solid var(--theme-divider,light-dark(#d2d2d7,#414145));border-radius:6px}
.pf-rule{height:38px;padding:6px;font-size:11px}
#proxies section .pf-rule .ui-select,#proxies section .pf-rule input.ui-input,#proxies section input[data-manual]{height:24px;min-height:0;font-size:11px;padding-block:0}
#proxies section input[aria-invalid]{border-color:#e33}
.pf-editor article{border:1px solid var(--edge);background:var(--theme-well,light-dark(#fafafb,#0e0e0f));padding:8px;max-height:160px;border-radius:6px;overflow:auto;font-size:12px}
.pf-editor article span{display:inline-block;border-radius:8px;padding:0 6px;line-height:20px;margin:2px;background:var(--panel)}
.pf-names{max-height:256px;overflow:auto}
.pf-names label{display:flex;gap:6px;align-items:center;height:28px;padding:0 6px;font-size:12px;cursor:pointer}
@media(min-width:769px){#px-folders{background:color-mix(in srgb,var(--panel) 80%,transparent);backdrop-filter:blur(24px)}}
#cn-detail #cn-proxies.cn-panel,#px-chain .dialog-body{padding:0}
#cn-proxies[hidden]{display:none!important}
.px-path{margin:12px 12px 0;padding:2px;height:26px;border-radius:24px;background:color-mix(in srgb,var(--text) 4%,var(--panel));scrollbar-width:none}
#px-chain .px-path{position:sticky;top:0;z-index:2}
#cn-proxies .px-path button,#px-chain .px-path button{flex:none;color:inherit;line-height:20px;font-size:12px;height:22px!important;padding:0 10px!important;border-radius:22px!important;transition:background .2s}
#cn-proxies .px-path button:hover,#px-chain .px-path button:hover{background:color-mix(in srgb,var(--text) 8%,transparent)}
.px-path button[aria-pressed=true]{background:var(--color-neutral,light-dark(#3a3a3a,#5e5e5e))!important;color:var(--color-neutral-content,#f5f5f7)!important;box-shadow:0 1px 2px #0002}
.px-path button:disabled{opacity:.6!important;cursor:not-allowed!important}
.px-path>span{margin-right:8px}
#cn-proxies .px-path>svg,#px-chain .px-path>svg{width:12px;height:12px}
#cn-proxies .px-node,#cn-proxies .px-card{line-height:normal;text-align:left}
#cn-proxies .px-line button{background:none;border:0}
#cn-proxies .px-head .px-title{font-size:17px}
#cn-proxies .px-card{overflow-wrap:normal}
#cn-proxies .px-body,#px-chain .px-body{max-height:none;overflow:visible}
#px-mobile{max-height:var(--panel-max);overflow:hidden;outline:none}
#px-mobile .px-body{max-height:min(432px,calc(var(--panel-max) - 96px))}
#proxies:has(#px-mobile[open]) #px-scroll{overflow:hidden}
#px-mobile .px-card [data-p=filter]{opacity:1}
#px-mobile .px-head{cursor:pointer}
#px-scroll{scrollbar-width:auto}
#px-scroll::-webkit-scrollbar{width:4px}
#px-scroll::-webkit-scrollbar-thumb{background:var(--border);border-radius:6px}
#proxies .px-title{padding:0;min-height:0;border:0}
#px-list{padding-bottom:calc(12px + var(--dock))}
#px-folders>div button{flex-shrink:0}
#proxies section input.ui-check{padding:0;min-height:16px}
#proxies .pf-names label{grid-template-columns:none}
#px-side>header>button,#proxies section button{min-height:0}
#proxies .px-card [data-p=hide]{width:20px;height:20px;background:color-mix(in srgb,currentColor 12%,transparent);border-radius:50%}
#proxies .px-card [data-p=hide]:active{transform:scale(.9)}
@media(max-width:768px){
 #px-scroll{scrollbar-width:none}
 #px-list .mini .px-line{align-content:start}
 #px-list .mini .px-head{padding:8px}#px-folders{top:87px}
 #px-list .mini .px-now{font-size:12px}#px-mobile .px-line .px-title{font-size:17px;font-weight:400}
 #px-mobile .px-title{text-align:left}
}
@media(prefers-reduced-motion:no-preference){
 .px-body,.px-dots,.px-bar{animation:ui-content .26s cubic-bezier(.34,.1,.2,1)}
 @keyframes ui-content{from{opacity:0}to{opacity:1}}
 @supports(animation-timeline:view()){
  #proxies[data-bounce] .mini{animation:ui-enter linear both;animation-timeline:view();animation-range:entry 0% entry 80%}
  @keyframes ui-enter{from{scale:.85;opacity:.5}to{scale:1;opacity:1}}
 }
}
#px-back i.ui-spin{background:none;width:16px;height:16px}
#px-folders button[data-p=manager]{border-radius:10px}
#px-folders>div button[data-p=tab]{font-size:14px}
#px-search input{background:var(--panel)}
#px-dialogs .dialog-body{padding:16px}
#px-dialogs #px-reset{padding:0 8px;background:var(--background);border-radius:0 10px 10px 0;height:32px}
#px-dialogs label span{display:inline-flex;align-items:center;gap:6px}
#proxies .px-card .px-filter input{min-height:0;height:28px}
@media(hover:none){.px-card:not(.panel) [data-p=filter]{opacity:1}}
@media(max-width:768px){#px-list{padding-right:12px}}
@media(min-width:721px) and (max-width:768px){#px-folders{top:47px}}

#px-tools>button:active{background:var(--theme-press,light-dark(#e5e5e7,#080809))!important;transform:translateY(.5px)}
#px-tools [data-p=all]:disabled{opacity:.45;cursor:default}
.px-head .px-pill:hover{background:var(--theme-press,light-dark(#e5e5e7,#080809))!important}
.px-filter [data-p=reset]{position:absolute;right:0;height:20px;width:20px}
#proxies .px-card [data-p=hide] svg{width:20px;height:20px}
#px-side strong{font-weight:400}
#proxies .dialog-head{font-size:16px}
#px-dialogs :is([data-open-dialog],[data-settings-link]){border:0;border-radius:10px;min-height:0}
#px-dialogs label span:has(#px-reset){gap:0}
#px-dialogs label span:has(#px-reset) input{border-radius:10px 0 0 10px}
@media(min-width:769px){.px-line>:is([data-p=filter],.px-filter,[data-p=hide],.px-pill):is(.px-meta+*,i+*){margin-left:auto}}
/* 5 添加规则 */
#proxies :is(#px-side,#px-manager) .pf-editor button[data-p=rule]{width:auto;height:24px;border-radius:10px;padding:0 8px;white-space:nowrap}
#proxies section input[data-manual]{height:24px!important}
/* 6 手机头：放大面板、单列、详情页签同一套 */
@media(max-width:768px){
 .px-card:not(.mini) .px-head{height:88px;padding:16px 16px 0;justify-content:flex-start}
 .px-card:not(.mini) .px-line{height:auto;min-height:0!important;gap:0 4px;align-items:flex-start}
 .px-card:not(.mini) .px-line .px-title{height:24px;margin:0 0 5.75px}
 .px-card:not(.mini) .px-line .px-meta{flex:0 1 auto}
 .px-card:not(.mini) .px-line>[data-p=filter]{width:24px;height:24px;margin:-3.75px 0 -3.75px 4px;opacity:1}
 .px-card:not(.mini) .px-line>.px-filter{margin:-5.75px 0 -5.75px 4px}
 .px-card:not(.mini) .px-line>i{height:16.5px;align-items:center}
 .px-card:not(.mini) .px-line>.ui-color-icon{top:16px;right:16px}
 .px-card:not(.mini) .px-line:has(>.ui-color-icon:not([data-broken])){padding-right:48px}
 .px-card:not(.mini) .px-second{margin-top:5.75px!important}
 #px-mobile .px-card .px-head{height:80px;padding:8px 8px 0}
 #px-mobile .px-card .px-line>.ui-color-icon{top:8px;right:8px}
 #px-mobile .px-card .px-body{margin-top:8px}
 #px-mobile .px-card .px-grid{padding-top:4px!important}
}
/* Detail actions share connection button styles. */
#connections #cn-proxies :is(.px-title,.px-pill,.px-line>[data-p=filter],.px-path button){min-height:0;border:0}
#connections #cn-proxies .px-path button:not([aria-pressed=true]):not(:hover){background:none}
#connections #cn-proxies .px-title{height:24px;padding:0}
#connections #cn-proxies .px-line>[data-p=filter]{height:24px}
#cn-proxies .px-card{margin-top:3px}
#cn-proxies .px-card .px-body{margin-top:12px}
#cn-proxies .px-path{display:inline-flex;max-width:calc(100% - 24px)}
@media(max-width:768px){#cn-detail:has(#cn-proxies:not([hidden])) .cn-tabs{margin-bottom:0}}
/* 5 补：桌面手动加入的筛选框 */
#proxies section input.ui-input[data-manual]{flex:none}

#ui-messages>div:before{content:"";position:absolute;inset:12px auto 12px 6px;width:4px;background:var(--accent);border-radius:4px}
#ui-messages i,#ui-messages button{flex:none}
#ui-messages span{overflow-wrap:anywhere;min-width:0}
.px-pill:has(.ui-dots){position:relative}
.px-pill:has(.ui-dots)>:first-child{visibility:hidden}
.px-pill .ui-dots{position:absolute;color:color-mix(in srgb,var(--text) 80%,transparent)}
@media(prefers-reduced-motion:reduce){
 :is(#proxies,#cn-proxies,#ui-messages) *, :is(#proxies,#cn-proxies,#ui-messages) *::after, #proxies dialog::backdrop{transition:none!important;animation:none!important}
 #ui-messages>div:after{display:none}
}

#px-mobile[open][data-leaving]{clip-path:inset(var(--clip) round 12px)}
#px-mobile[data-leaving]::backdrop{background:transparent}
#px-mobile[data-leaving] .px-body{opacity:0;transition:opacity .18s;animation:none}
#px-mobile[data-leaving]>*{pointer-events:none}
@starting-style{
 #px-mobile[open]{clip-path:inset(var(--clip) round 12px)}
 #px-mobile[open]::backdrop{background:transparent}
}
.px-card:has(>.ui-retiring){position:relative}
.ui-retiring{position:absolute;inset:80px 16px auto;overflow:hidden;max-height:432px;pointer-events:none;background:var(--panel);animation:ui-content .26s reverse both}
@media(max-width:768px){.ui-retiring{top:96px}}
#proxies .ui-dialog:focus{outline:none}
#px-mobile .px-speed{gap:12px}
:is(#proxies,#cn-proxies) [data-p=filter] svg{width:14px;height:14px;color:color-mix(in srgb,var(--text) 70%,transparent)}
"###),

    ("settings.css", r###"#page:has(#settings:not([data-setup])){background:var(--background);border:0;padding:0 0 var(--dock);overflow-x:hidden;scroll-padding-bottom:var(--dock)}
#page:has(#settings)>h1{display:none}
#settings{--st-sub:var(--theme-section,light-dark(#6f6f71,#767677));--edge:color-mix(in srgb,var(--text) 10%,transparent);--st-hover:color-mix(in srgb,var(--text) 5%,transparent);font-size:14px;line-height:20px;margin:auto;max-width:1024px}
#settings :is(h2,h3,h4){margin:0}
#settings h2{font-size:20px;line-height:28px;letter-spacing:-.5px;font-weight:600}
#settings h3{padding:20px 4px 8px;letter-spacing:.6px;text-transform:uppercase;font-size:12px;line-height:16px;font-weight:500;color:var(--st-sub)}
#settings h3:first-of-type{padding-top:8px}
#settings small{display:block;font-size:12px;color:color-mix(in srgb,var(--text) 60%,transparent);font-weight:400}
#settings svg{width:16px;height:16px;flex:none;pointer-events:none}
#settings :is(button,a){display:inline-flex;align-items:center;justify-content:center;gap:6px;min-height:0;min-width:0;cursor:pointer;color:inherit;text-decoration:none}
#settings button:not(.ui-select,[data-option]){padding:0 8px;background:transparent;border:none;border-radius:8px;height:32px}
#settings button:focus-visible{outline:2px solid var(--color-primary);outline-offset:1px}
#settings button:not(.ui-select,[data-option]):hover{background:var(--st-hover)}
#settings button:not(.ui-select,[data-option]):active{background:var(--edge)}
#settings.wide{display:grid;grid-template-columns:224px minmax(0,1fr);gap:32px;padding:24px}
#settings aside{display:flex;z-index:3;position:sticky;top:0;align-items:center}
#settings.wide aside{top:24px;align-items:stretch;flex-direction:column;height:calc(100dvh - 48px);padding:8px;border-radius:12px}
#settings.wide aside h2{padding-left:8px}
#settings button.st-status{height:20px;margin:4px 0 16px;justify-content:flex-start;color:color-mix(in srgb,var(--text) 55%,transparent)}
#settings button.st-status:hover{color:inherit}
#settings .st-status span,#be-current{overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
.st-dot{height:8px;width:8px;flex:none;background:color-mix(in srgb,var(--text) 25%,transparent);border-radius:50%}
#app:has(#rail[data-phase=online]) .st-dot{background:var(--color-backend-online,#6ea68e)}
#app:has(#rail:is([data-phase=offline],[data-phase=rejected])) .st-dot{background:light-dark(#ff3b30,#ff453a)}
#settings.wide nav{flex:1;overflow:auto;padding:4px;margin-top:12px}
#settings.wide nav button{width:100%;height:36px;justify-content:flex-start;gap:10px;font-size:13px;padding:6px 10px;margin-bottom:4px}
#settings.wide nav svg{width:18px;height:18px;stroke-width:1.75}
#settings.wide nav [aria-current=true]{background:var(--theme-press,light-dark(#e1e1e3,#161616));font-weight:500;box-shadow:inset 0 0 0 1px color-mix(in srgb,var(--text) 3%,transparent)}
#settings article{padding:16px;border-radius:16px;min-width:0}
#settings article header,.st-brand,.st-backend,.st-row,.st-field,.st-backend a{display:flex;align-items:center;gap:12px}
#settings article header{margin-bottom:20px}
#settings article header small{font-size:14px;color:var(--st-sub);margin-top:2px}
#settings article header i,#settings.index article i{display:grid;place-items:center;width:44px;height:44px;flex:none;background:var(--panel);border-radius:12px;box-shadow:0 1px 2px rgb(0 0 0/.05)}
#settings article header svg{width:24px;height:24px}
.st-card{background:var(--panel);border-radius:12px}
.st-card>:first-child{border-radius:12px 12px 0 0}
.st-card>:last-child{border-radius:0 0 12px 12px}
.st-card>:only-child{border-radius:12px}
.st-card>*+*{border-top:1px solid var(--theme-divider,light-dark(#ededed,#2d2d2f))}
.st-row,.st-backend{padding:8px 16px;min-height:48px;justify-content:space-between;scroll-margin-top:20px;outline:0}
.st-row label{display:block;min-width:0;overflow-wrap:anywhere}
.st-row.sub{padding-left:28px;background:var(--theme-well,light-dark(#fcfcfd,#151517))}
.st-row:focus-visible{outline:2px solid var(--color-primary);outline-offset:-2px}
#settings label[for=updates]{cursor:pointer}
@media(max-width:639px){#settings .st-row.wrap{flex-wrap:wrap;padding-block:12px}#settings .st-row.wrap .st-field{flex:1 1 100%}#settings .st-field #custom-background-image{flex:1;min-width:0}}
.st-field{flex:none;gap:6px;max-width:100%}
.st-field input[type=number]{width:80px}
.st-field input[type=url]{width:100%}
.st-field:has(input[type=url]){flex:1;min-width:180px}
#settings .st-field .ui-select{width:96px;justify-content:flex-start}
#settings #language-trigger,#settings #font-trigger,#settings #emoji-trigger{width:192px}
#settings .st-row .st-help{vertical-align:middle;padding:0;height:20px;opacity:.65}
#settings .st-backend button{max-width:55%}
.st-backend a{flex-wrap:wrap}
.st-brand{padding:8px 0 16px;color:var(--st-sub)}
#settings .st-brand a{font-size:18px;font-weight:600;color:var(--text)}
.st-brand code{font-size:12px}
.st-search{position:relative}
.st-search>svg{position:absolute;left:10px;top:8px;opacity:.45;z-index:2}
#st-query{width:100%;padding-left:32px}
#st-results:not(:empty){position:absolute;top:38px;width:100%;z-index:4;max-height:min(416px,60dvh);overflow:auto;padding:4px;background:var(--panel);border-radius:8px;box-shadow:0 10px 28px #0002}
#st-results h4{font-size:12px;font-weight:500;opacity:.55;padding:8px 12px 4px}
#settings #st-results button,#settings.index article button{justify-content:flex-start;gap:12px;min-height:56px;height:auto;padding:10px 12px;width:100%;text-align:left;font-weight:500}
#st-results span,#settings.index article span{flex:1}
#settings #st-results button[aria-selected=true]{background:var(--background)}
#settings #st-results p{text-align:center;padding:24px 0;opacity:.55}
#settings .dialog-body{overflow:auto;padding:16px;overscroll-behavior:contain}
#st-custom details{border:1px solid var(--edge);border-radius:12px;margin-top:12px}
#st-custom summary,#st-custom label{display:flex;align-items:center;gap:8px;padding:0 12px;cursor:pointer}
#st-custom summary{height:48px;font-size:16px;font-weight:500;list-style:none}
#st-custom summary span{flex:1}
#st-custom details[open] summary>svg{transform:rotate(90deg)}
#st-custom details>div{display:grid;grid-template-columns:repeat(2,minmax(0,1fr))}
#st-custom label{border-top:1px solid var(--edge);min-height:45px}
#st-custom label:nth-child(even){border-left:1px solid var(--edge)}
#st-custom label input{width:20px;height:20px;min-height:0;accent-color:var(--color-primary);flex:none}
#st-config [data-action=reset-settings]{float:right;font-size:11px}
#st-config .st-row:has(#skip-confirm){display:none}
#st-config :is(.st-card:has(#auto-import-settings:checked),.st-card:has(#skip-confirm:not(:checked))) .st-row:has(#skip-confirm){display:flex}
#st-error{color:light-dark(#b91c1c,#fca5a5)}
#settings:not(.wide) aside{max-width:896px;margin:auto;gap:8px;padding:8px;background:color-mix(in srgb,var(--panel) 50%,transparent);backdrop-filter:blur(24px);box-shadow:0 1px 4px #0001;flex-wrap:wrap}
#settings:not(.wide) aside strong{font-size:16px}
#settings:not(.wide) .st-status{flex:1;font-size:12px;margin:0;border-left:1px solid var(--edge);border-radius:0}
#settings:not(.wide) .st-search{width:100%}
#settings.single:not([data-search]) .st-search{display:none}
#settings.single [data-select=st-section]{max-width:42%;font-weight:600;width:auto}
#settings:not(.wide) article{max-width:768px;margin:24px auto;scroll-margin-top:60px}
#settings.index nav{margin-top:16px}
#settings.index article button{min-height:75px}
#settings.index article i{width:36px;height:36px;background:var(--background);border-radius:8px}
#settings.index article i svg{width:20px;height:20px}
#settings.index article button+button{border-top:1px solid var(--edge)}
#page:has(#settings.single){scroll-padding-top:48px}
#page:has(#settings.single[data-search]){scroll-padding-top:88px}
#settings #st-clear{position:absolute;right:4px;top:4px;padding:4px;height:24px;z-index:2}
#settings #st-query:placeholder-shown+#st-clear{display:none}
#settings #st-query{padding-right:30px}
#settings #st-custom{width:min(672px,100%)}
#settings #st-config [data-action=reset-settings]{height:24px;margin-left:auto;margin-right:8px}
#settings[data-setup]{position:absolute;width:0;height:0}
#be-start #setup-config{margin-left:auto;flex:none;font-size:12px;min-height:24px;background:none;border:0}
#be-start #setup-config{width:auto}
@media(max-width:768px){
 #settings:not(.wide) aside{background:var(--panel)}
 #settings:not(.wide) article{margin:12px}
 #settings.index article{padding:16px 0}
 #st-custom details>div{grid-template-columns:1fr}
 #st-custom label:nth-child(even){border-left:none}
 .st-row.wrap,.st-backend{flex-wrap:wrap}
 .st-row.wrap .st-field{flex:1 1 100%}
 #settings .st-field{max-width:62%}
 #settings .wrap .st-field{max-width:100%}
}
@media(prefers-reduced-motion:no-preference){
 #settings [data-flash]{animation:st-focus .6s 2}
 #settings[data-mobile][data-enter] article{animation:st-enter .35s cubic-bezier(.32,.72,0,1)}
 #settings.index[data-mobile] article{animation-name:st-return}
}
@keyframes st-focus{50%{box-shadow:inset 0 0 0 4px color-mix(in srgb,var(--color-primary) 30%,transparent)}}
@keyframes st-enter{from{transform:translateX(100%)}}
@keyframes st-return{from{transform:translateX(-25%);opacity:0}}
#st-keys .dialog-body>div{display:flex;align-items:center;gap:8px;padding:8px 12px;margin-bottom:8px;border-radius:8px;background:color-mix(in srgb,var(--background) 60%,transparent)}
#st-keys label{flex:1}
#st-keys input{width:112px;text-align:center}
#st-keys p{font-size:12px;line-height:16px}
#st-duplicates{color:light-dark(#974000,#ffb156)}
#st-keys [data-reset-key=all]{float:right}
.st-icon{display:flex;gap:12px;padding:8px;align-items:center;border:1px solid var(--edge);border-radius:8px;margin-bottom:8px}
.st-icon[data-index=new]{border:2px dashed var(--color-base-300);padding:12px}
.st-icon[data-over]{border-color:var(--color-primary);background:var(--st-hover)}
.st-icon>div{display:grid;flex:1;min-width:0;gap:4px}
.st-icon [data-name]{width:min(168px,100%)}
#settings .st-icon button[data-icon=upload]{width:40px;height:40px;background:var(--background);flex:none}
#settings .st-icon[data-index=new] button[data-icon=upload]{width:48px;height:48px}
.st-icon img{width:28px;height:28px;object-fit:contain}
.st-icon[data-index=new] img{width:32px;height:32px}
@media(max-width:768px){
 html:has(#page[data-no-pull]),#page[data-no-pull]{overscroll-behavior-y:none}
 #page[data-sliding]{transition:translate .35s cubic-bezier(.32,.72,0,1)}
}
@media(max-width:768px) and (prefers-reduced-motion:no-preference){
 #page[data-arrival=next]>:is(#connections,#logs,#proxies,#settings,#overview){animation:st-enter .35s cubic-bezier(.32,.72,0,1)}
 #page[data-arrival=prev]>:is(#connections,#logs,#proxies,#settings,#overview){animation:st-enter-back .35s cubic-bezier(.32,.72,0,1)}
 #page[data-bounce] :is(#logs[data-style=card] .log-item,#connections[data-layout=card] .cn-row,#px-list .px-card:not(.mini)){animation:st-bounce .32s ease-out}
}
@media(min-width:769px) and (prefers-reduced-motion:no-preference){
 #page[data-arrival]>:is(#connections,#logs,#proxies,#settings,#overview){animation:st-appear .2s ease-out}
}
@keyframes st-enter-back{from{transform:translateX(-100%)}}
@keyframes st-appear{from{opacity:0}}
@keyframes st-bounce{from{scale:.85;opacity:0}70%{scale:1.02}}

#settings .st-field :is(#font-trigger,#emoji-trigger,#dark-theme-trigger){width:192px}
#settings .st-field #default-theme-trigger{width:152px}
.ui-menu:has([data-swatch]){padding:0}
.ui-menu [data-swatch][role=option]{height:32px;border-radius:0;color:var(--color-base-content);background:var(--color-base-100)}
.ui-menu [data-swatch][aria-selected=true],.ui-menu [data-swatch][role=option]:hover{background:var(--color-base-200)}
.ui-menu [data-swatch]::before{content:"";background:var(--color-primary);width:20px;height:12px;border-radius:2px}
#settings .st-field #custom-background-image{width:153px}
#settings .st-field input[type=range]{width:144px;border:0;padding:0;accent-color:var(--color-primary)}
#settings .st-field output{min-width:36px;text-align:right;font-variant-numeric:tabular-nums}
#st-theme h3{display:flex;align-items:center;gap:12px;font:inherit;font-size:16px;margin:12px 0}
#st-theme h3:before,#st-theme h3:after{content:"";height:1px;background:var(--edge);flex:1}
#st-theme section{display:grid;grid-template-columns:repeat(3,1fr);gap:10px}
#st-theme section.st-colors{grid-template-columns:repeat(4,minmax(0,1fr))}
#st-theme label{display:flex;align-items:center;justify-content:space-between;gap:4px;font-size:12px;line-height:16px}
#st-theme .st-colors label{flex-direction:column;overflow-wrap:anywhere;text-align:center}
#st-theme input[type=color]{width:24px;height:24px;min-height:0;border:2px solid var(--text);border-radius:4px;padding:0;cursor:pointer}
#st-theme input[type=color]::-webkit-color-swatch-wrapper{padding:0}
#st-theme input[type=color]::-webkit-color-swatch{border:none}
#st-theme input[type=text]{width:80px}
#st-base-trigger{width:104px}
#settings :is(.st-main,#custom-css[data-active]){background:var(--color-primary)!important;color:var(--color-primary-content)}
#st-theme footer,#st-css footer{background:var(--panel);height:49px;display:flex;align-items:center;gap:6px;position:sticky;bottom:-16px;margin:16px -16px -16px;padding:8px 16px;border-top:1px solid var(--edge)}
#st-theme footer a,#st-css-save{margin-left:auto}
#st-code{width:100%;height:256px;font:12px/16px monospace;color:inherit;background:var(--background);border:1px solid var(--edge);border-radius:8px;padding:8px}
@media(max-width:600px){
 #st-theme section:not(.st-colors){grid-template-columns:1fr}
 #st-theme footer{font-size:12px;padding-inline:6px;gap:2px}
}
:root[data-wall]{background:center center/cover fixed no-repeat var(--color-base-200)}
[data-wall] #app{--panel:color-mix(in srgb,var(--color-base-100) var(--wall-opacity),transparent);--background:color-mix(in srgb,var(--color-base-200) var(--wall-opacity),transparent);--color-primary:color-mix(in srgb,var(--theme-solid) max(60%,var(--wall-opacity)),transparent)}
[data-wall] body,[data-wall] #app,[data-wall] #app #page{background:transparent}
[data-wall] :is(.px-card,#px-side,#cn-scroll,.log-item,#settings.wide>aside,#settings article,.be-card){backdrop-filter:blur(var(--wall-blur))}
[data-wall] :is(#settings.wide>aside,#settings article){border-radius:12px;background:var(--panel)}
[data-wall] :is(.ui-menu,dialog,#primary-nav,.cn-tools,#px-top,#log-controls){backdrop-filter:blur(max(12px,var(--wall-blur)))}
[data-wall] dialog{--panel:color-mix(in srgb,var(--color-base-100) max(70%,var(--wall-opacity)),transparent)}
[data-wall] #settings[data-enter] article,[data-wall] #page{animation:none!important}
:root{--theme-solid:var(--color-primary)}
#settings .st-backend{flex-direction:column;align-items:stretch}
#settings .st-backend button{max-width:100%;justify-content:start;background:var(--background)}
#be-current{flex:1;text-align:left}
.st-empty{text-align:center;color:var(--st-sub);padding:32px}
#settings :is(.st-row,.st-field) button:not(.ui-select,.st-help,[data-clear]),#settings [data-preset],#settings #updates{background:var(--color-base-200,var(--background));font-weight:600;border-radius:8px;padding:0 8px;min-width:32px;height:32px}
#st-config .st-row:has(#import-settings-url){flex-wrap:wrap}
#st-config .st-field{flex:1 1 100%;min-width:0;max-width:100%}
#st-config .st-field input{min-width:0;flex:1}
#st-config [data-tip]{display:inline-flex;vertical-align:middle;margin-left:4px}
#st-config [hidden],#settings [hidden]{display:none!important}
:is(#settings,#proxies,#logs) input[type=number]{appearance:textfield}
:is(#settings,#proxies,#logs) input::-webkit-inner-spin-button,:is(#settings,#proxies,#logs) input::-webkit-outer-spin-button{appearance:none}
#settings .st-field input[type=range]{appearance:none;width:min(192px,36vw);height:24px;min-height:0;background:linear-gradient(var(--color-base-300),var(--color-base-300)) center/100% 5px no-repeat}
#settings input[type=range]::-webkit-slider-thumb{appearance:none;width:20px;height:20px;border-radius:50%;background:var(--color-primary);border:3px solid var(--panel);box-shadow:0 0 2px var(--text)}
#settings .st-field:has(:is(#custom-background-image,#default-theme)){gap:0;position:relative}
#settings .st-field:has(#custom-background-image) [data-clear]{position:absolute;right:32px}
#settings #custom-background-image{padding-right:30px}
#settings .st-field :is(#custom-background-image,#default-theme-trigger){border-radius:8px 0 0 8px}
#settings .st-field :is(#st-add-theme,#st-upload){border-radius:0 8px 8px 0}
.st-icon>div{position:relative}
.st-icon [data-url]{min-width:0;width:100%;padding-right:30px}
#settings .st-icon [data-icon=clear]{position:absolute;right:0;bottom:0}
.st-icon [data-url]:placeholder-shown+button{visibility:hidden}
[data-wall] #settings .st-row.sub{background:transparent}
[data-wall] #settings.wide nav button[aria-current=true]{background:var(--st-hover)}
:is(#st-custom label,#cn-labels [popover],#shared-confirm) input[type=checkbox]{appearance:none;display:inline-grid;place-content:center;flex:none;width:18px;height:18px;min-height:0;border:1px solid var(--color-base-300);border-radius:5px;padding:0}
:is(#st-custom label,#cn-labels [popover],#shared-confirm) input[type=checkbox]:checked{background:var(--color-primary);color:var(--color-primary-content)}
:is(#st-custom label,#cn-labels [popover],#shared-confirm) input[type=checkbox]:checked:after{content:"";width:9px;height:5px;border:solid currentColor;border-width:0 0 2px 2px;transform:translateY(-1px) rotate(-45deg)}
#settings .st-backend a{justify-content:flex-start}
#settings #st-custom [data-preset]{background:var(--color-base-200,var(--background));margin-right:6px}
#settings .st-field :is(#default-theme-trigger,#custom-background-image){border-radius:8px 0 0 8px}
#settings .st-field button:is(#st-add-theme,#st-upload){border-radius:0 8px 8px 0}
#settings .st-field input[type=range]{background:linear-gradient(to right,var(--color-primary) var(--fill),var(--background) var(--fill)) center/100% 18px no-repeat;border-radius:12px}
#settings input[type=range]::-webkit-slider-thumb{width:16px;height:16px;border:2px solid var(--color-primary);background:var(--panel)}
#shared-confirm[data-import] label{justify-content:flex-start;padding-inline:0;gap:6px}

/* Keep the joined fields aligned with the 192px theme and language selectors. */
#settings article .st-field>button:not(.ui-select,[data-clear]),#st-config .st-row button[aria-label]{width:40px;flex:0 0 40px}
#settings article .st-field:has(:is(#default-theme,#custom-background-image,#dark-theme,#font,#emoji,#language)){
  width:192px;max-width:192px;flex:0 0 192px
}
#settings article .st-row:has(#custom-background-image){flex-wrap:nowrap;padding-block:8px}
#settings article .st-field #custom-background-image{flex:0 0 153px}
#settings #st-upload{margin-left:-1px}
#settings .st-field:has(#custom-background-image) [data-clear]{right:40px}
#settings article .st-field:has(input[type=url]){position:relative;flex:0 1 347px}
#settings article .st-field:has(#geoip-asn-database-url){flex-basis:344px}
#settings article .st-field input[type=url]{min-width:0;padding-right:36px}
#settings article .st-field input[type=url]+button[data-clear]{position:absolute;right:12px;width:20px;height:20px;padding:0}
#settings article .st-field :is(#proxy-group-icon-size,#proxy-group-icon-margin){width:96px}
#settings article .st-field:has(input[type=number]){gap:12px}
#settings .st-field output{position:absolute;width:1px;height:1px;min-width:0;overflow:hidden;clip-path:inset(50%)}
#settings article .st-field input[type=range]{width:192px;margin:0}
#settings #updates,#settings dialog footer button:not(.ui-select),#settings dialog .dialog-head button:not([data-close-dialog],[data-action=reset-settings]),#be-start #setup-config,
#be-manager footer button,.ui-confirm .ui-confirm-actions button{padding-inline:12px;font-size:14px;min-width:52px}
#settings #st-theme footer a{padding:0 12px;height:32px;font-size:14px;white-space:nowrap;background:var(--background);border-radius:8px}
#settings #st-config .st-field{gap:0;flex:0 1 238px;min-width:0}
#st-config #import-settings-url{border-radius:8px 0 0 8px}
#settings #st-config [data-action=import-url]{border-radius:0 8px 8px 0}
#st-config :is(#st-url-help,#st-url-reset){order:1;margin-left:12px}
#settings #st-config .dialog-head [data-action=reset-settings]{height:24px}
#settings .dialog-head [data-close-dialog],.be-card .dialog-head [data-close-dialog]{height:24px;width:24px;min-height:0;padding:0}

#settings .st-icon{gap:8px}
#settings #st-custom label input[type=checkbox],#cn-labels [popover] input[type=checkbox]{width:20px;height:20px}
#cn-labels .cn-label-edit input[data-label-value]:has(~[data-names]:empty){grid-column:2/4}
#cn-labels [data-names]:empty{display:none}
#settings .st-brand{padding-top:0}
@media(max-width:768px){
  #settings.index article{padding-top:8px}
  #settings article .st-field:has(input[type=url]){flex:1 1 100%;max-width:100%}
}
@media(max-width:360px){
  #settings:not(.index) article{padding-inline:4px}
  #settings article .st-row{gap:6px;padding-inline:10px}
}
#settings #st-config .dialog-head [data-action=reset-settings]{font-size:12px;padding:0 5px;margin-right:8px}

#settings #st-config #st-url-help{margin-left:8px}
#settings #st-config [data-action=import-url]{margin-left:-1px}
#settings #st-config #import-settings-url{max-width:174px}
#settings #st-theme footer{padding-inline:8px;gap:8px}
@media(max-width:360px){
  #settings #st-theme footer{gap:2px;padding-inline:4px}
  #settings #st-theme #st-base-trigger{min-width:0;flex:1}
}
#settings #st-keys [data-reset-key=all]{padding-inline:12px;font-size:14px}
#be-manager footer button,.ui-confirm .ui-confirm-actions button{padding-inline:11px}
#settings .st-field:has(#updates){flex:none}
"###),

    ("style.css", r###"@import "./themes.css";
@import "./settings.css";
@import "./proxies.css";
:root {
  color-scheme: light;
  --background: #f5f5f7;
  --panel: #fff;
  --text: #1d1d1f;
  --border: #aeb7bf;
  --link: #19528c;
  --upload: #1d5895;
  --download: #1a755e;
  --color-base-300: light-dark(#d2d2d7, #424245);
  --color-primary: light-dark(#454a51, #f5f5f7);
  --color-neutral: light-dark(#3a3a3a, #5e5e5e);
  color: var(--text);
  background: var(--background);
  font:
    16px/1.5 'MiSans-VF',
    Twemoji,
    system-ui;
}

@media (prefers-color-scheme: dark) {
  :root[data-theme='system'] {
    color-scheme: dark;
    --background: #000;
    --panel: #1d1d1f;
    --text: #f5f5f7;
    --border: #5b6672;
    --link: #9ac2ff;
    --upload: #9ac2ff;
    --download: #74d4b3;
  }
}

:root[data-theme='dark'] {
  color-scheme: dark;
  --background: #000;
  --panel: #1d1d1f;
  --text: #f5f5f7;
  --border: #5b6672;
  --link: #9ac2ff;
  --upload: #9ac2ff;
  --download: #74d4b3;
}

* {
  box-sizing: border-box;
}
body {
  margin: 0;
}
#recovery {
  background: var(--panel);
}

a {
  color: var(--link);
}
button,
input,
select {
  min-height: 2.5rem;
  font: inherit;
}
input,
select,
button {
  border: 1px solid var(--border);
  border-radius: 0.3rem;
  padding-inline: 0.55rem;
}
form,
.settings {
  display: grid;
  gap: 0.65rem;
  align-items: start;
  max-width: 28rem;
  margin-bottom: 0.75rem;
}
label {
  display: grid;
  gap: 0.25rem;
}
h1 {
  margin-block: 0.8rem;
  font-size: 1.55rem;
}
.brand-icon {
  vertical-align: middle;
  margin-inline-end: 0.65rem;
}
main {
  background: var(--panel);
  border: 1px solid var(--border);
  padding: 0.75rem;
}
#feedback:empty {
  display: none;
}
[hidden] {
  display: none !important;
}
#recovery {
  padding: 0.8rem;
}
#recovery a {
  display: inline-block;
  margin-inline-end: 0.8rem;
}
.scroll {
  overflow: auto;
}
table {
  border-collapse: collapse;
  width: 100%;
}
th,
td {
  text-align: start;
  padding: 0.45rem;
  border-bottom: 1px solid var(--border);
  overflow-wrap: anywhere;
}
#log-rows li {
  overflow-wrap: anywhere;
  white-space: pre-wrap;
}
canvas {
  width: 100%;
  height: 13rem;
  display: block;
}
.chart-legend {
  display: flex;
  gap: 1rem;
}
.chart-legend :first-child {
  color: var(--upload);
}
.chart-legend :last-child {
  color: var(--download);
}

/* One route list serves both sidebar and floating dock. */
#app {
  display: flex;
  height: 100dvh;
  overflow: hidden;
  --dock: 0px;
  --edge: color-mix(in srgb, var(--text) 8%, transparent);
  --selection: color-mix(in srgb, var(--text) 9%, transparent);
  --slide: cubic-bezier(0.32, 0.72, 0, 1);
}
#workspace {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  padding-top: env(safe-area-inset-top);
}
/* A visible notice takes the safe inset instead of the control bar. */
#workspace {
  --safe-top: 0px;
}
#workspace:has(#logs):not(
    :has(
      #feedback:not(:empty),
      :is(#log-warning, #storage-warning, #skip-notice):not([hidden]),
      #connection-status:not([data-phase='online'], [data-phase='connecting'])
    )
  ) {
  --safe-top: env(safe-area-inset-top);
  padding-top: 0;
}
#page {
  flex: 1;
  min-height: 0;
  overflow: auto;
  padding-bottom: calc(12px + var(--dock));
}
#page:has(#logs) {
  overflow: hidden;
}
#notices {
  max-height: 30dvh;
  overflow: auto;
  flex: none;
  font-size: 14px;
  overflow-wrap: anywhere;
}
#feedback,
#connection-status,
#log-warning,
#storage-warning,
#skip-notice {
  margin: 0;
  padding: 4px 12px;
}
#connection-status:is([data-phase='online'], [data-phase='connecting']) {
  position: absolute;
  clip-path: inset(50%);
  width: 1px;
  height: 1px;
  overflow: hidden;
  padding: 0;
}
#log-warning,
#storage-warning,
#skip-notice {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}
#storage-warning {
  flex-wrap: wrap;
  gap: 4px 8px;
}
#storage-text {
  flex: 1 1 280px;
}
:is(#storage-warning, #skip-notice) button {
  flex: none;
  margin-inline-start: auto;
  height: 32px;
  min-height: 0;
  padding: 0 16px;
  border: 0;
  border-radius: 10px;
  background: var(--panel);
  color: inherit;
  cursor: pointer;
}
#rail {
  z-index: 4;
  flex: none;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  width: 72px;
  padding: 8px 0;
  background: var(--background);
  box-shadow: inset -1px 0 color-mix(in srgb, var(--color-base-300) 30%, transparent);
  transition: width 0.32s cubic-bezier(0.34, 0.1, 0.2, 1);
}
#primary-nav {
  position: relative;
  display: flex;
  flex-direction: column;
  flex: none;
  --item: 40px;
  --gap: 6px;
  gap: var(--gap);
  margin-top: 4px;
  width: 40px;
}
#primary-nav a,
#rail-actions button,
#backend-menu :is(div, a) {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 10px;
  color: var(--text);
  text-decoration: none;
  border-radius: 8px;
}
#primary-nav a {
  height: var(--item);
  position: relative;
  font: inherit;
  font-size: 13px;
  line-height: 20px;
}
#rail i,
#rail svg {
  display: block;
  flex: none;
  width: 20px;
  height: 20px;
}
#primary-nav :is(i, svg) {
  width: 18px;
  height: 18px;
  stroke-width: 1.75;
}
#nav-slider {
  position: absolute;
  inset: 0 0 auto;
  height: var(--item);
  border-radius: 8px;
  background: var(--selection);
  box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--text) 3%, transparent);
  transform: translateY(calc(var(--active) * (var(--item) + var(--gap))));
  transition: transform 0.24s var(--slide);
  pointer-events: none;
}
#primary-nav a[aria-current] {
  font-weight: 500;
}
#rail :is(a, button):focus-visible {
  outline: 2px solid var(--color-primary);
  outline-offset: 1px;
}
@media (hover: hover) {
  #rail :is(a, button):hover {
    background: color-mix(in srgb, var(--text) 5%, transparent);
  }
}
#rail :is(a, button):active {
  background: color-mix(in srgb, var(--text) 10%, transparent);
}
#rail-actions {
  display: flex;
  flex-direction: column;
  gap: 8px;
  align-items: center;
}
#rail-actions button {
  width: 32px;
  height: 32px;
  min-height: 0;
  border: none;
  border-radius: 50%;
  padding: 0;
  background: var(--background);
  cursor: pointer;
}
#backend-toggle {
  position: relative;
  anchor-name: --backend;
}
.phase-dot {
  display: block;
  flex: none;
  width: 8px;
  height: 8px;
  border-radius: 50%;
  background: #dd6344;
}
#rail[data-phase='online'] .phase-dot {
  background: #6ea68e;
}
#rail:is([data-phase='connecting'], [data-phase='retrying']) .phase-dot {
  background: #e09b32;
}
#backend-name,
#current-backend {
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
  flex: 1;
  text-align: left;
}
#backend-menu {
  position: fixed;
  inset: auto auto 48px 76px;
  margin: 0;
  width: 224px;
  padding: 4px;
  border: 1px solid var(--edge);
  border-radius: 8px;
  color: var(--text);
  font-size: 14px;
  background: var(--panel);
  backdrop-filter: blur(8px);
  box-shadow:
    0 10px 15px -3px #0001,
    0 4px 6px -4px #0002;
}
#backend-menu :is(div, a) {
  height: 32px;
  gap: 8px;
  justify-content: flex-start;
  padding: 6px 8px;
  border-radius: 6px;
}
#backend-menu div {
  background: color-mix(in srgb, var(--color-primary) 10%, transparent);
  margin-bottom: 8px;
}
#backend-menu a {
  position: relative;
}
#backend-menu a::before {
  content: '';
  position: absolute;
  top: -4px;
  left: 0;
  right: 0;
  border-top: 1px solid color-mix(in srgb, var(--text) 10%, transparent);
}
#backend-menu :is(i, svg),
#backend-toggle i:last-child :is(svg) {
  width: 16px;
  height: 16px;
  opacity: 0.75;
}
#rail:not([data-expanded])
  :is(#sidebar-toggle i:last-child, #backend-name, #backend-toggle i:last-child),
#rail[data-expanded] :is(#sidebar-toggle i:first-child, #backend-toggle i:first-child) {
  display: none;
}
#rail:not([data-expanded]) #backend-toggle .phase-dot {
  position: absolute;
  bottom: 2px;
  right: 2px;
}
@media (width>768px) {
  #rail:not([data-expanded]) #primary-nav a span {
    display: none;
  }
  #rail[data-expanded] {
    width: 256px;
    padding-inline: 8px;
  }
  #rail[data-expanded] #primary-nav {
    --item: 36px;
    --gap: 4px;
    width: calc(100% - 8px);
  }
  #rail[data-expanded] #primary-nav a {
    justify-content: start;
    padding: 6px 10px;
    overflow: hidden;
    white-space: nowrap;
  }
  #rail[data-expanded] #rail-actions {
    width: 100%;
    align-items: start;
    background: var(--panel);
    border-radius: 12px;
    padding: 8px;
  }
  #rail[data-expanded] #backend-toggle {
    width: 100%;
    border-radius: 10px;
    padding: 0 12px;
    font-size: 14px;
  }
  #rail[data-expanded] ~ #backend-menu {
    left: 16px;
    bottom: 100px;
  }
  #rail:not([data-expanded]) #primary-nav a:is(:hover, :focus-visible)::after {
    content: attr(aria-label);
    position: absolute;
    left: calc(100% + 8px);
    z-index: 1;
    padding: 5px 9px;
    background: var(--color-neutral);
    color: #f5f5f7;
    border-radius: 4px;
    font: inherit;
    font-size: 14px;
    line-height: 1.4;
    box-shadow:
      0 4px 6px -1px #0002,
      0 2px 4px -2px #0002;
    white-space: nowrap;
    pointer-events: none;
  }
  #rail:not([data-expanded]) #primary-nav a:is(:hover, :focus-visible)::before {
    content: '';
    position: absolute;
    left: 100%;
    border: 4px solid transparent;
    border-right-color: var(--color-neutral);
  }
}
@media (width>768px) and (max-height: 299px) {
  #rail {
    overflow: auto;
  }
}
#split-overview[aria-pressed='true'] {
  background: var(--color-primary);
  color: var(--color-primary-content,var(--panel));
}
@keyframes nav-tap {
  35% {
    transform: scale(0.85) rotate(-10deg);
  }
  65% {
    transform: scale(1.08);
  }
}
@media (prefers-reduced-motion: no-preference) {
  #primary-nav a[aria-current] i {
    animation: nav-tap 0.65s ease-out;
  }
}
@media (max-width: 768px) {
  #app {
    --dock: calc(70px + env(safe-area-inset-bottom));
  }
  #rail {
    position: fixed;
    inset: auto 12px calc(8px + env(safe-area-inset-bottom));
    width: auto;
    height: 62px;
    padding: 4px;
    border-radius: 999px;
    border: 1px solid var(--edge);
    background: color-mix(in srgb, var(--panel) 20%, transparent);
    backdrop-filter: blur(20px) saturate(180%);
    box-shadow:
      0 4px 16px color-mix(in srgb, var(--text) 6%, transparent),
      inset 0 1px 0 #ffffff59,
      inset 0 0 0 1px #ffffff0f;
    transition: none;
  }
  #app::after {
    content: '';
    position: fixed;
    inset: auto 0 0;
    height: env(safe-area-inset-bottom);
    pointer-events: none;
    background: linear-gradient(transparent, rgb(0 0 0 / 18%));
  }
  #rail-actions {
    display: none;
  }
  #primary-nav {
    --item: 52px;
    width: 100%;
    margin: 0;
    flex-direction: row;
    gap: 0;
  }
  #primary-nav a {
    flex: 1;
    min-width: 0;
    flex-direction: column;
    gap: 2px;
    border-radius: 999px;
    font-size: 10px;
    line-height: 1.2;
    font-weight: 500;
    letter-spacing: 0.1px;
    color: color-mix(in srgb, var(--text) 75%, transparent);
  }
  #primary-nav a span {
    display: block;
    min-height: 0;
    align-content: center;
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  #primary-nav :is(i, svg) {
    width: 20.8px;
    height: 20.8px;
    stroke-width: 1.5;
  }
  #primary-nav a[aria-current] {
    font-weight: 600;
    color: var(--theme-selected-ink,var(--color-primary));
  }
  #nav-slider {
    width: calc(100% / var(--count));
    border-radius: 999px;
    box-shadow: none;
    transform: translateX(calc(100% * var(--active)));
    transition-duration: 0.35s;
  }
  #rail #primary-nav a:focus-visible {
    outline-offset: -2px;
  }
  #primary-nav a:active {
    scale: 0.92;
  }
}
@media (prefers-reduced-motion: reduce) {
  #rail,
  #nav-slider {
    transition: none;
  }
}

/* Shared first connection and backend editor. */
#app:has(#be-start) #rail,#page:has(#be-start)>h1,#workspace:has(#be-start) #connection-status{display:none}
#page:has(#be-start){display:flex;align-items:safe center;justify-content:center;background:light-dark(#fafafb,#0e0e0f);padding:16px 0}
.be-card{background:var(--panel);color:var(--text);width:min(384px,90%);padding:20px 24px;border-radius:12px;font-size:14px;line-height:20px;overflow-wrap:anywhere}
#be-start{border:1px solid var(--edge)}
#be-start>header{padding-bottom:12px;border-bottom:1px solid var(--edge);margin-bottom:16px;font-size:16px;font-weight:600}
.be-card header,.be-card footer,.be-row,.be-row button,#backend-menu button{display:flex;align-items:center;gap:8px}
.be-card header{font-weight:500;font-size:16px;line-height:24px;margin-bottom:12px}
.be-card small,.be-row small{display:block;font-weight:400;font-size:12px;line-height:16px;color:color-mix(in srgb,var(--text) 60%,transparent)}
.be-card form{gap:12px;margin:0;max-width:none}
.be-card label,.be-card input,.be-card select{min-width:0;width:100%}
.be-card :is(input,select,button),#backend-menu button{min-height:32px;border-radius:8px;border:1px solid var(--edge);background:var(--background);color:inherit;font:inherit}
.be-card input,.be-card select{background:var(--panel)}
.be-card button,#backend-menu button{cursor:pointer}
.be-card button:disabled{opacity:.45;cursor:default}
.be-address{display:grid;grid-template-columns:96px 1fr 80px;gap:8px}
.be-card small:empty{display:none}
.be-card [id$="-error"],#be-state[data-phase=failed],#be-failure p{color:light-dark(#ff3b30,#ff453a);margin-top:-8px}
.be-card [data-invalid]{border-color:light-dark(#ff3b30,#ff453a)}
.be-card [role=status]{font-size:12px;min-height:20px}
#be-state[data-phase=online]{color:light-dark(#218447,#30d158)}
.be-card footer{justify-content:flex-end}
.be-card .be-primary{background:var(--color-primary);color:var(--color-primary-content,var(--panel));padding-inline:16px}
#be-start footer>button,#be-manager>.be-primary{width:100%}
#be-start [data-action=be-list]{margin-top:12px}
#be-manager{width:min(448px,100%);padding:16px;overflow:auto}
#be-manager .dialog-body{padding:0;margin-bottom:12px;max-height:50dvh}
#be-manager .dialog-head{padding:0 0 8px}
#be-manager .be-row,#backend-menu .be-row{border:0;border-radius:8px;gap:4px;margin:0 0 4px;min-height:32px;padding:2px 4px}
#be-manager .be-row[aria-current=true],#backend-menu .be-row[aria-current=true]{background:color-mix(in srgb,var(--color-primary) 10%,transparent)}
#be-manager .be-row button,#backend-menu button,.be-card header button{background:transparent;border:0;min-height:24px;padding:4px}
.be-row button[data-action^=be-switch-],#backend-menu>button{flex:1;min-width:0;text-align:left}
.be-row span{flex:1;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
.be-row em{font:500 10px/16px inherit;opacity:.7}
.be-row [data-sort-handle]{touch-action:none;cursor:grab}
.be-row :is(svg,i),.be-card header svg{width:16px;height:16px;flex:none}
.be-row .be-dot{width:8px;height:8px;border-radius:50%;background:var(--border)}
.be-row[data-phase=online] .be-dot{background:#6ea68e}
.be-row[data-phase=failed] .be-dot{background:light-dark(#ff3b30,#ff453a)}
#be-failure{gap:12px;overflow:auto}
#be-failure::backdrop{background:color-mix(in srgb,var(--background) 80%,transparent);backdrop-filter:blur(8px)}
#be-failure p{margin:0;background:light-dark(#ff3b301a,#ff453a1a);padding:8px;border-radius:8px}
#be-failure footer button{flex:1}
#shared-confirm p{white-space:pre-line}
@media(max-width:640px){#page:has(#be-start){align-items:flex-start}.be-card{padding:16px}.be-address{grid-template-columns:86px 1fr 72px}}
/* Keep the shared popover after both its anchors and outside hidden phone rail actions. */
@media(max-width:768px){
  #backend-menu{inset:25dvh 12px auto auto}
}
#backend-menu{max-height:60dvh;overflow:auto;max-width:calc(100vw - 16px)}
#backend-menu .be-row>button,#backend-menu>button{width:100%;border-radius:6px;display:flex;justify-content:flex-start}
#backend-menu>button{border-top:1px solid var(--edge);border-radius:0;padding:6px 8px}
#backend-menu button:hover{background:var(--background)}
#backend-menu .be-row:not([data-phase]) .be-dot{background:transparent;border:2px solid var(--edge);border-top-color:var(--text);animation:be-wait 1s linear infinite}
@keyframes be-wait{to{transform:rotate(1turn)}}
@supports (top:anchor(bottom)){
  #app:has(.st-backend) #backend-menu{
    position-anchor:auto;
    width:max(224px,anchor-size(width,224px));inset:anchor(bottom,25dvh) auto auto clamp(8px,anchor(left,8px),calc(100vw - 232px));
    margin-block:4px;position-try-fallbacks:flip-block;
  }
}
.be-language,.be-card [role=status]{display:flex;align-items:center;justify-content:space-between;gap:6px}
.be-language{margin-top:16px}
.be-card [data-tip] svg,.be-card button svg,#be-failure svg{width:16px;height:16px;vertical-align:middle;pointer-events:none}
.be-card .ui-select{display:flex;align-items:center;justify-content:space-between;padding:4px 8px}
.be-address .ui-select{width:100%}
#be-state[data-phase=password]{color:var(--theme-meta)}
#be-state svg{width:16px;height:16px;vertical-align:middle;margin-right:4px}
#be-state b{background:var(--background);border-radius:6px;display:inline-block;margin-right:6px;padding:2px 5px;font-weight:inherit}
#be-setup .dialog-head{padding-inline:0}
#be-manager .dialog-head{display:flex;justify-content:space-between;border-bottom:1px solid var(--edge)}
#be-manager [data-sort-handle]{opacity:.3}
#be-manager :is([data-action^=be-edit],[data-action^=be-delete]){opacity:.4}
#be-manager .be-row button:hover{opacity:1}
.be-row em,.st-backend a small{font-style:normal;font-size:10px;font-weight:500;line-height:16px;background:var(--background);padding:2px 5px;border-radius:6px;white-space:nowrap}
.be-row span{display:flex;gap:4px;align-items:center;flex-wrap:wrap}
.be-row span small{width:100%}
#backend-menu{max-height:calc(100dvh - 64px);overflow:auto;max-width:calc(100vw - 16px)}
#backend-menu>button{width:100%;border-top:1px solid var(--edge);border-radius:0;padding:8px}
#backend-menu .be-dot,#be-manager .be-dot{width:8px;height:8px;flex:none;background:color-mix(in srgb,var(--text) 25%,transparent)}
#backend-menu [data-phase=online] .be-dot,#be-manager [data-phase=online] .be-dot{background:var(--color-backend-online,#6ea68e)}
#backend-menu [data-phase=failed] .be-dot,#be-manager [data-phase=failed] .be-dot{background:light-dark(#ff3b30,#ff453a)}
@keyframes be-spin{to{transform:rotate(360deg)}}
#app [data-phase=connecting] .be-dot,#app:has(#rail[data-phase=connecting]) .st-dot{background:transparent;border:1px solid currentColor;border-right-color:transparent;animation:be-spin .8s linear infinite}
#be-failure[open]{position:fixed;inset:0;margin:auto;width:min(420px,92vw);height:fit-content;max-height:90dvh;display:flex;flex-direction:column;padding:24px;border-radius:16px;transform:none;animation:none}
#be-failure header svg{width:36px;height:36px;padding:8px;border-radius:10px;background:#ff453a20;color:light-dark(#ff3b30,#ff453a)}
#be-failure h4{display:flex;align-items:center;gap:8px;margin:4px 0;font-size:12px;color:var(--theme-meta)}
#be-failure h4:before,#be-failure h4:after{content:"";height:1px;background:var(--edge);flex:1}
#be-failure [data-backend]{display:flex;align-items:center;gap:8px;justify-content:center;padding:6px 10px}
#be-failure [data-backend] span{flex:1;text-align:left}
#shared-confirm[data-import] [data-confirm]{background:var(--color-primary);color:var(--color-primary-content)}
#shared-confirm[data-import] p{max-height:45dvh;overflow:auto;overflow-wrap:anywhere}
.be-card [data-action=be-retry],.be-language span{flex:none;white-space:nowrap}
.be-card .be-language .ui-select{flex:1;width:auto}
.be-card [data-tip]{display:inline-flex;vertical-align:middle}
.be-card .be-address{grid-template-columns:minmax(72px,25%) minmax(0,1fr) minmax(52px,21%)}
.be-card .be-address .ui-select{font-size:12px;padding-inline:4px}
#app:has(.st-backend) #backend-menu{max-height:min(60dvh,calc(100dvh - 64px))}
#ui-messages .switch-name{display:inline-block;vertical-align:bottom;max-width:100%;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
#ui-messages .switch-state{flex:none;white-space:pre}
@media(max-width:768px){
  #ui-messages [data-key=switch]>span{display:flex}
  #ui-messages .switch-address{display:none}
  #be-start .be-address .ui-select{padding-right:18px}
  #be-start .be-address .ui-select::after{right:6px}
}
#shared-confirm .dialog-body>strong{padding-inline:0}

.be-card .be-address{grid-template-columns:96px minmax(0,1fr) 80px}
.be-card [role=status] [data-action=be-retry]{min-height:0;height:24px;padding:0 7px;background:none;border:0}
#be-manager .dialog-head,#be-setup .dialog-head{margin:-8px -8px 0;padding:8px 0 8px 8px}
#backend-menu .be-row{padding:0}
#backend-menu .be-row>button,#backend-menu>button{height:32px;padding:4px 8px}
#be-failure[open]{width:min(384px,92vw);border:1px solid var(--edge)}
#be-failure>button{border:0;background:transparent}
#be-manager .dialog-head [data-action=be-close]{height:24px;width:24px;min-height:0;padding:0;justify-content:center}
#be-manager .dialog-head{margin:-16px -16px 12px;padding-inline:16px 8px}
@media(max-width:640px){
  #be-start{width:min(384px,90vw);padding-inline:24px}
}
"###),

    ("themes.css", r###"/* Presets and contrast adjustments, design section 3. Preserve system fallbacks. */
:root[data-theme="light"], [data-swatch="light"], :root[data-theme=custom] {
  color-scheme: light;
  --color-base-100: #ffffff;
  --color-base-200: #f5f5f7;
  --color-base-300: #d2d2d7;
  --color-base-content: #1d1d1f;
  --color-primary: #454a51;
  --color-primary-content: #ffffff;
  --color-secondary: #6e6e73;
  --color-secondary-content: #ffffff;
  --color-accent: #86868b;
  --color-accent-content: #1d1d1f;
  --color-neutral: #3a3a3a;
  --color-neutral-content: #f5f5f7;
  --color-info: #5ac8fa;
  --color-info-content: #ffffff;
  --color-success: #34c759;
  --color-success-content: #ffffff;
  --color-warning: #ff9500;
  --color-warning-content: #ffffff;
  --color-error: #ff3b30;
  --color-error-content: #ffffff;
  --color-backend-online: #6ea68e;
  --radius-selector: .5rem;
  --radius-field: .625rem;
  --radius-box: .75rem;
  --line-width: 1px;
  --depth: 0;
  --noise: 0;
  --theme-node0: #31835d;
  --theme-node1: #b35f00;
  --theme-node2: #d13f50;
  --theme-tone0: #2a7d57;
  --theme-tone1: #ac5900;
  --theme-tone2: #ca384a;
  --theme-block0: #55a57d;
  --theme-block1: #e99622;
  --theme-block2: #d74554;
  --theme-tip-yellow: #f7a235;
  --theme-pill: #f5f5f7;
  --theme-meta: #757576;
  --theme-protocol: #6f6f71;
  --theme-count: #747475;
  --theme-speed: #757576;
  --theme-traffic: #757576;
  --theme-selected-ink: #454a51;
}
:root[data-theme="dark"], [data-swatch="dark"] {
  color-scheme: dark;
  --color-base-100: #1d1d1f;
  --color-base-200: #000000;
  --color-base-300: #424245;
  --color-base-content: #f5f5f7;
  --color-primary: #f5f5f7;
  --color-primary-content: #1d1d1f;
  --color-secondary: #a1a1a6;
  --color-secondary-content: #1d1d1f;
  --color-accent: #86868b;
  --color-accent-content: #1d1d1f;
  --color-neutral: #5e5e5e;
  --color-neutral-content: #f5f5f7;
  --color-info: #64d2ff;
  --color-info-content: #ffffff;
  --color-success: #30d158;
  --color-success-content: #1c1c1e;
  --color-warning: #ff9f0a;
  --color-warning-content: #1c1c1e;
  --color-error: #ff453a;
  --color-error-content: #ffffff;
  --color-backend-online: #6ea68e;
  --radius-selector: .5rem;
  --radius-field: .625rem;
  --radius-box: .75rem;
  --line-width: 1px;
  --depth: 0;
  --noise: 0;
  --theme-node0: #55a57d;
  --theme-node1: #ffc504;
  --theme-node2: #f4606c;
  --theme-tone0: #55a57d;
  --theme-tone1: #ffc504;
  --theme-tone2: #f4606c;
  --theme-block0: #55a57d;
  --theme-block1: #ffc504;
  --theme-block2: #f4606c;
  --theme-tip-yellow: #ffc504;
  --theme-pill: #111112;
  --theme-meta: #848486;
  --theme-protocol: #939394;
  --theme-count: #9c9c9e;
  --theme-speed: #9f9fa1;
  --theme-traffic: #848486;
  --theme-selected-ink: #f5f5f7;
}
:root[data-theme="light-neutral"], [data-swatch="light-neutral"] {
  color-scheme: light;
  --color-base-100: #fdfcfa;
  --color-base-200: #f4f2f1;
  --color-base-300: #d9d5cd;
  --color-base-content: #2b2926;
  --color-primary: #44403c;
  --color-primary-content: #faf9f7;
  --color-secondary: #78716c;
  --color-secondary-content: #faf9f7;
  --color-accent: #57534e;
  --color-accent-content: #faf9f7;
  --color-neutral: #44403c;
  --color-neutral-content: #f5f4f1;
  --color-info: #64748b;
  --color-info-content: #ffffff;
  --color-success: #6e8b78;
  --color-success-content: #ffffff;
  --color-warning: #b39468;
  --color-warning-content: #ffffff;
  --color-error: #a86b66;
  --color-error-content: #ffffff;
  --color-backend-online: #6c8f80;
  --radius-selector: .5rem;
  --radius-field: .625rem;
  --radius-box: .75rem;
  --line-width: 1px;
  --depth: 0;
  --noise: 0;
  --theme-node0: #3c7f67;
  --theme-node1: #a66408;
  --theme-node2: #c43e45;
  --theme-tone0: #357961;
  --theme-tone1: #9f5d00;
  --theme-tone2: #bf3940;
  --theme-block0: #3d8168;
  --theme-block1: #c78534;
  --theme-block2: #bd373f;
  --theme-tip-yellow: #d18e3f;
  --theme-pill: #f4f2f1;
  --theme-meta: #747370;
  --theme-protocol: #6f6e6b;
  --theme-count: #73726f;
  --theme-speed: #747370;
  --theme-traffic: #747370;
  --theme-selected-ink: #44403c;
}
:root[data-theme="dark-neutral"], [data-swatch="dark-neutral"] {
  color-scheme: dark;
  --color-base-100: #262626;
  --color-base-200: #1a1a1a;
  --color-base-300: #404040;
  --color-base-content: #e5e5e5;
  --color-primary: #c1bcb6;
  --color-primary-content: #1c1c1e;
  --color-secondary: #9f9b95;
  --color-secondary-content: #1c1c1e;
  --color-accent: #88847e;
  --color-accent-content: #1c1c1e;
  --color-neutral: #6c6c6c;
  --color-neutral-content: #fafafa;
  --color-info: #94a3b8;
  --color-info-content: #1c1c1e;
  --color-success: #00935d;
  --color-success-content: #1c1c1e;
  --color-warning: #cc9c1f;
  --color-warning-content: #1c1c1e;
  --color-error: #c43e45;
  --color-error-content: #1c1c1e;
  --color-backend-online: #6c8f80;
  --radius-selector: .5rem;
  --radius-field: .625rem;
  --radius-box: .75rem;
  --line-width: 1px;
  --depth: 0;
  --noise: 0;
  --theme-node0: #579b81;
  --theme-node1: #cc9c1f;
  --theme-node2: #ea6163;
  --theme-tone0: #53977d;
  --theme-tone1: #cc9c1f;
  --theme-tone2: #e55d5f;
  --theme-block0: #53977d;
  --theme-block1: #cc9c1f;
  --theme-block2: #e55d5f;
  --theme-tip-yellow: #cc9c1f;
  --theme-pill: #212121;
  --theme-meta: #8d8d8d;
  --theme-protocol: #939393;
  --theme-count: #979797;
  --theme-speed: #989898;
  --theme-traffic: #8d8d8d;
  --theme-selected-ink: #c1bcb6;
}
:root[data-theme="halloween"], [data-swatch="halloween"] {
  color-scheme: dark;
  --color-base-100: #1b1816;
  --color-base-200: #0b0908;
  --color-base-300: #000000;
  --color-base-content: #cdcdcd;
  --color-primary: #ff8f00;
  --color-primary-content: #131616;
  --color-secondary: #7a00c2;
  --color-secondary-content: #e3d4f6;
  --color-accent: #42aa00;
  --color-accent-content: #000000;
  --color-neutral: #2f1b05;
  --color-neutral-content: #d1ccc7;
  --color-info: #2563eb;
  --color-info-content: #d2e2ff;
  --color-success: #18a34a;
  --color-success-content: #000a02;
  --color-warning: #d97708;
  --color-warning-content: #110500;
  --color-error: #f35248;
  --color-error-content: #140202;
  --color-backend-online: #6ea68e;
  --radius-selector: .5rem;
  --radius-field: .625rem;
  --radius-box: 1rem;
  --line-width: 1px;
  --depth: 1;
  --noise: 0;
  --theme-node0: #55a57d;
  --theme-node1: #ffc504;
  --theme-node2: #f4606c;
  --theme-tone0: #55a57d;
  --theme-tone1: #ffc504;
  --theme-tone2: #f4606c;
  --theme-block0: #55a57d;
  --theme-block1: #ffc504;
  --theme-block2: #f4606c;
  --theme-tip-yellow: #ffc504;
  --theme-pill: #141210;
  --theme-meta: #828180;
  --theme-protocol: #7f7f7e;
  --theme-count: #858383;
  --theme-speed: #868584;
  --theme-traffic: #828180;
  --theme-selected-ink: #ff8f00;
}
:root[data-theme="forest"], [data-swatch="forest"] {
  color-scheme: dark;
  --color-base-100: #1b1717;
  --color-base-200: #161212;
  --color-base-300: #110d0d;
  --color-base-content: #cac9c9;
  --color-primary: #1fb854;
  --color-primary-content: #000000;
  --color-secondary: #1eb88e;
  --color-secondary-content: #000c07;
  --color-accent: #1fb8ab;
  --color-accent-content: #010c0b;
  --color-neutral: #19362d;
  --color-neutral-content: #cdd3d1;
  --color-info: #00b5ff;
  --color-info-content: #000000;
  --color-success: #00a96e;
  --color-success-content: #000000;
  --color-warning: #ffbe00;
  --color-warning-content: #000000;
  --color-error: #ff5861;
  --color-error-content: #000000;
  --color-backend-online: #6ea68e;
  --radius-selector: .5rem;
  --radius-field: .625rem;
  --radius-box: 1rem;
  --line-width: 1px;
  --depth: 0;
  --noise: 0;
  --theme-node0: #55a57d;
  --theme-node1: #ffc504;
  --theme-node2: #f4606c;
  --theme-tone0: #55a57d;
  --theme-tone1: #ffc504;
  --theme-tone2: #f4606c;
  --theme-block0: #55a57d;
  --theme-block1: #ffc504;
  --theme-block2: #f4606c;
  --theme-tip-yellow: #ffc504;
  --theme-pill: #191515;
  --theme-meta: #848282;
  --theme-protocol: #828080;
  --theme-count: #848282;
  --theme-speed: #848282;
  --theme-traffic: #828080;
  --theme-selected-ink: #1fb854;
}
:root[data-theme="dracula"], [data-swatch="dracula"] {
  color-scheme: dark;
  --color-base-100: #282a36;
  --color-base-200: #232530;
  --color-base-300: #1f202a;
  --color-base-content: #f8f8f3;
  --color-primary: #ff79c6;
  --color-primary-content: #16050e;
  --color-secondary: #bd93f9;
  --color-secondary-content: #0d0815;
  --color-accent: #ffb86c;
  --color-accent-content: #160d04;
  --color-neutral: #414558;
  --color-neutral-content: #d6d7db;
  --color-info: #8be9fd;
  --color-info-content: #071316;
  --color-success: #51fa7b;
  --color-success-content: #021505;
  --color-warning: #f1fa8c;
  --color-warning-content: #141507;
  --color-error: #ff5555;
  --color-error-content: #160202;
  --color-backend-online: #6ea68e;
  --radius-selector: .5rem;
  --radius-field: .625rem;
  --radius-box: 1rem;
  --line-width: 1px;
  --depth: 0;
  --noise: 0;
  --theme-node0: #55a57d;
  --theme-node1: #ffc504;
  --theme-node2: #f5616d;
  --theme-tone0: #55a57d;
  --theme-tone1: #ffc504;
  --theme-tone2: #f4606c;
  --theme-block0: #55a57d;
  --theme-block1: #ffc504;
  --theme-block2: #f4606c;
  --theme-tip-yellow: #ffc504;
  --theme-pill: #262833;
  --theme-meta: #909195;
  --theme-protocol: #a3a4a5;
  --theme-count: #a4a5a7;
  --theme-speed: #a5a6a7;
  --theme-traffic: #929396;
  --theme-selected-ink: #ffa4d5;
}
:root[data-theme="night"], [data-swatch="night"] {
  color-scheme: dark;
  --color-base-100: #0f172a;
  --color-base-200: #0c1425;
  --color-base-300: #0a1120;
  --color-base-content: #c9cbd0;
  --color-primary: #3abdf8;
  --color-primary-content: #010d15;
  --color-secondary: #818cf8;
  --color-secondary-content: #060715;
  --color-accent: #f471b5;
  --color-accent-content: #14040c;
  --color-neutral: #1e293b;
  --color-neutral-content: #cdd0d4;
  --color-info: #0ca5e9;
  --color-info-content: #000000;
  --color-success: #2ed4bf;
  --color-success-content: #01100d;
  --color-warning: #f4bf51;
  --color-warning-content: #140d02;
  --color-error: #fb7085;
  --color-error-content: #150406;
  --color-backend-online: #6ea68e;
  --radius-selector: .5rem;
  --radius-field: .625rem;
  --radius-box: 1rem;
  --line-width: 1px;
  --depth: 0;
  --noise: 0;
  --theme-node0: #55a57d;
  --theme-node1: #ffc504;
  --theme-node2: #f4606c;
  --theme-tone0: #55a57d;
  --theme-tone1: #ffc504;
  --theme-tone2: #f4606c;
  --theme-block0: #55a57d;
  --theme-block1: #ffc504;
  --theme-block2: #f4606c;
  --theme-tip-yellow: #ffc504;
  --theme-pill: #0e1628;
  --theme-meta: #7c808b;
  --theme-protocol: #7e828c;
  --theme-count: #7f828d;
  --theme-speed: #7f838e;
  --theme-traffic: #7c808b;
  --theme-selected-ink: #3abdf8;
}
:root[data-theme="dim"], [data-swatch="dim"] {
  color-scheme: dark;
  --color-base-100: #2a303c;
  --color-base-200: #242933;
  --color-base-300: #20252e;
  --color-base-content: #b2ccd6;
  --color-primary: #9fe88d;
  --color-primary-content: #091307;
  --color-secondary: #ff7d5d;
  --color-secondary-content: #160503;
  --color-accent: #c792e9;
  --color-accent-content: #0e0813;
  --color-neutral: #1c212b;
  --color-neutral-content: #b2ccd6;
  --color-info: #28ebff;
  --color-info-content: #011316;
  --color-success: #62efbd;
  --color-success-content: #03140d;
  --color-warning: #efd057;
  --color-warning-content: #141003;
  --color-error: #ffae9b;
  --color-error-content: #160b09;
  --color-backend-online: #6ea68e;
  --radius-selector: .5rem;
  --radius-field: .625rem;
  --radius-box: 1rem;
  --line-width: 1px;
  --depth: 0;
  --noise: 0;
  --theme-node0: #58a87f;
  --theme-node1: #ffc504;
  --theme-node2: #fc6773;
  --theme-tone0: #55a57d;
  --theme-tone1: #ffc504;
  --theme-tone2: #f86470;
  --theme-block0: #55a57d;
  --theme-block1: #ffc504;
  --theme-block2: #f4606c;
  --theme-tip-yellow: #ffc504;
  --theme-pill: #272d38;
  --theme-meta: #889ca6;
  --theme-protocol: #80939d;
  --theme-count: #879ba6;
  --theme-speed: #889ca6;
  --theme-traffic: #889ca6;
  --theme-selected-ink: #9fe88d;
}
:root[data-theme="nord"], [data-swatch="nord"] {
  color-scheme: light;
  --color-base-100: #eceff4;
  --color-base-200: #e5e9f0;
  --color-base-300: #d8dee9;
  --color-base-content: #2e3440;
  --color-primary: #5e81ac;
  --color-primary-content: #03060b;
  --color-secondary: #81a1c1;
  --color-secondary-content: #06090d;
  --color-accent: #88c0d0;
  --color-accent-content: #070d10;
  --color-neutral: #4c566a;
  --color-neutral-content: #d8dee9;
  --color-info: #b48ead;
  --color-info-content: #0c070b;
  --color-success: #a3be8d;
  --color-success-content: #0a0d07;
  --color-warning: #ebcb8b;
  --color-warning-content: #130f07;
  --color-error: #bf616a;
  --color-error-content: #0d0304;
  --color-backend-online: #6ea68e;
  --radius-selector: .5rem;
  --radius-field: .625rem;
  --radius-box: .5rem;
  --line-width: 1px;
  --depth: 0;
  --noise: 0;
  --theme-node0: #257954;
  --theme-node1: #a75500;
  --theme-node2: #c53346;
  --theme-tone0: #217550;
  --theme-tone1: #a35000;
  --theme-tone2: #c12e43;
  --theme-block0: #55a57d;
  --theme-block1: #e99622;
  --theme-block2: #d74554;
  --theme-tip-yellow: #f7a235;
  --theme-pill: #e5e9f0;
  --theme-meta: #676c76;
  --theme-protocol: #636972;
  --theme-count: #666c75;
  --theme-speed: #676c76;
  --theme-traffic: #676c76;
  --theme-selected-ink: #3a5b84;
}
:root[data-theme="sunset"], [data-swatch="sunset"] {
  color-scheme: dark;
  --color-base-100: #121c22;
  --color-base-200: #0e171e;
  --color-base-300: #091319;
  --color-base-content: #9fb9d0;
  --color-primary: #ff865b;
  --color-primary-content: #160603;
  --color-secondary: #fd6f9c;
  --color-secondary-content: #160409;
  --color-accent: #b387fa;
  --color-accent-content: #0c0615;
  --color-neutral: #1b262c;
  --color-neutral-content: #94a0a9;
  --color-info: #89e0eb;
  --color-info-content: #071213;
  --color-success: #addfad;
  --color-success-content: #0b120b;
  --color-warning: #f1c892;
  --color-warning-content: #140f08;
  --color-error: #febbbd;
  --color-error-content: #160d0d;
  --color-backend-online: #6ea68e;
  --radius-selector: .5rem;
  --radius-field: .625rem;
  --radius-box: 1rem;
  --line-width: 1px;
  --depth: 0;
  --noise: 0;
  --theme-node0: #55a57d;
  --theme-node1: #ffc504;
  --theme-node2: #f4606c;
  --theme-tone0: #55a57d;
  --theme-tone1: #ffc504;
  --theme-tone2: #f4606c;
  --theme-block0: #55a57d;
  --theme-block1: #ffc504;
  --theme-block2: #f4606c;
  --theme-tip-yellow: #ffc504;
  --theme-pill: #111a20;
  --theme-meta: #718596;
  --theme-protocol: #708495;
  --theme-count: #718596;
  --theme-speed: #718596;
  --theme-traffic: #728798;
  --theme-selected-ink: #ff865b;
}
:root[data-theme="abyss"], [data-swatch="abyss"] {
  color-scheme: dark;
  --color-base-100: #001e29;
  --color-base-200: #00111d;
  --color-base-300: #000611;
  --color-base-content: #ffd6a7;
  --color-primary: #bdff00;
  --color-primary-content: #417600;
  --color-secondary: #cebef4;
  --color-secondary-content: #564775;
  --color-accent: #505050;
  --color-accent-content: #f8f8f8;
  --color-neutral: #003843;
  --color-neutral-content: #ffd6a7;
  --color-info: #00bafe;
  --color-info-content: #042e49;
  --color-success: #01df72;
  --color-success-content: #022d14;
  --color-warning: #ffbf00;
  --color-warning-content: #854200;
  --color-error: #f04e4f;
  --color-error-content: #690000;
  --color-backend-online: #6ea68e;
  --radius-selector: .5rem;
  --radius-field: .625rem;
  --radius-box: .5rem;
  --line-width: 1px;
  --depth: 1;
  --noise: 0;
  --theme-node0: #55a57d;
  --theme-node1: #ffc504;
  --theme-node2: #f4606c;
  --theme-tone0: #55a57d;
  --theme-tone1: #ffc504;
  --theme-tone2: #f4606c;
  --theme-block0: #55a57d;
  --theme-block1: #ffc504;
  --theme-block2: #f4606c;
  --theme-tip-yellow: #ffc504;
  --theme-pill: #001925;
  --theme-meta: #8c826f;
  --theme-protocol: #998770;
  --theme-count: #998b74;
  --theme-speed: #998c75;
  --theme-traffic: #8c826f;
  --theme-selected-ink: #bdff00;
}
:root[data-theme="cupcake"], [data-swatch="cupcake"] {
  color-scheme: light;
  --color-base-100: #faf7f5;
  --color-base-200: #efeae6;
  --color-base-300: #e6e2df;
  --color-base-content: #291334;
  --color-primary: #44ebd3;
  --color-primary-content: #005d58;
  --color-secondary: #f9cbe5;
  --color-secondary-content: #a0004a;
  --color-accent: #ffd6a7;
  --color-accent-content: #9f2d00;
  --color-neutral: #262629;
  --color-neutral-content: #e4e4e7;
  --color-info: #00a4f2;
  --color-info-content: #042e49;
  --color-success: #00ba7b;
  --color-success-content: #002c21;
  --color-warning: #eeaf00;
  --color-warning-content: #411e03;
  --color-error: #fe1c55;
  --color-error-content: #4d0218;
  --color-backend-online: #6ea68e;
  --radius-selector: .5rem;
  --radius-field: .625rem;
  --radius-box: 1rem;
  --line-width: 2px;
  --depth: 1;
  --noise: 0;
  --theme-node0: #2c7e59;
  --theme-node1: #ad5a00;
  --theme-node2: #cc3a4c;
  --theme-tone0: #217651;
  --theme-tone1: #a55200;
  --theme-tone2: #c23044;
  --theme-block0: #55a57d;
  --theme-block1: #e99622;
  --theme-block2: #d74554;
  --theme-tip-yellow: #f7a235;
  --theme-pill: #efeae6;
  --theme-meta: #7a6c7f;
  --theme-protocol: #746578;
  --theme-count: #796b7e;
  --theme-speed: #7a6c7f;
  --theme-traffic: #7a6c7f;
  --theme-selected-ink: #01675b;
}
:root[data-theme="dark-daisyui5"], [data-swatch="dark-daisyui5"] {
  color-scheme: dark;
  --color-base-100: #1d232a;
  --color-base-200: #191e24;
  --color-base-300: #15191e;
  --color-base-content: #ecf9ff;
  --color-primary: #605dff;
  --color-primary-content: #edf1fe;
  --color-secondary: #f43098;
  --color-secondary-content: #f9e4f0;
  --color-accent: #00d3bb;
  --color-accent-content: #084d49;
  --color-neutral: #09090b;
  --color-neutral-content: #e4e4e7;
  --color-info: #00bafe;
  --color-info-content: #042e49;
  --color-success: #00d390;
  --color-success-content: #004c39;
  --color-warning: #fcb700;
  --color-warning-content: #793205;
  --color-error: #ff637d;
  --color-error-content: #4d0218;
  --color-backend-online: #6ea68e;
  --radius-selector: .5rem;
  --radius-field: .625rem;
  --radius-box: .5rem;
  --line-width: 1px;
  --depth: 1;
  --noise: 0;
  --theme-node0: #55a57d;
  --theme-node1: #ffc504;
  --theme-node2: #f4606c;
  --theme-tone0: #55a57d;
  --theme-tone1: #ffc504;
  --theme-tone2: #f4606c;
  --theme-block0: #55a57d;
  --theme-block1: #ffc504;
  --theme-block2: #f4606c;
  --theme-tip-yellow: #ffc504;
  --theme-pill: #1b2127;
  --theme-meta: #828c92;
  --theme-protocol: #97a1a7;
  --theme-count: #98a2a9;
  --theme-speed: #99a3aa;
  --theme-traffic: #828c92;
  --theme-selected-ink: #a6b1ff;
}
:root[data-theme="light-monet"], [data-swatch="light-monet"] {
  color-scheme: light;
  --color-base-100: oklch(100% 0 0);
  --color-base-200: #f2f2f2;
  --color-base-300: #e5e6e6;
  --color-base-content: #1f2937;
  --color-primary: var(--primary, oklch(49.12% 0.3096 275.75));
  --color-primary-content: var(--onPrimary, #d4dbff);
  --color-secondary: var(--secondary, oklch(69.71% 0.329 342.55));
  --color-secondary-content: var(--onSecondary, oklch(98.71% 0.0106 342.55));
  --color-accent: var(--tertiary, oklch(76.76% 0.184 183.61));
  --color-accent-content: var(--onTertiary, #00100d);
  --color-neutral: var(--surface, #2b3440);
  --color-neutral-content: var(--onSurface, #d7dde4);
  --color-info: #5ac8fa;
  --color-info-content: #ffffff;
  --color-success: #34c759;
  --color-success-content: #ffffff;
  --color-warning: #ff9500;
  --color-warning-content: #ffffff;
  --color-error: #ff3b30;
  --color-error-content: #ffffff;
  --color-backend-online: #6ea68e;
  --radius-selector: 1rem;
  --radius-field: 0.5rem;
  --radius-box: 1rem;
  --line-width: 1px;
  --depth: 0;
  --noise: 0;
  --size-selector: 0.25rem;
  --size-field: 0.25rem;
  --theme-node0: #31835d;
  --theme-node1: #b35f00;
  --theme-node2: #d13f50;
  --theme-tone0: #287b56;
  --theme-tone1: #aa5700;
  --theme-tone2: #c83648;
  --theme-block0: #55a57d;
  --theme-block1: #e99622;
  --theme-block2: #d74554;
  --theme-tip-yellow: #f7a235;
  --theme-pill: #f2f2f2;
  --theme-meta: #70767f;
  --theme-protocol: #666e77;
  --theme-count: #6f757e;
  --theme-speed: #70767f;
  --theme-traffic: #70767f;
  --theme-selected-ink: #4a00ff;
}
:root[data-theme="dark-monet"], [data-swatch="dark-monet"] {
  color-scheme: dark;
  --color-base-100: #1d232a;
  --color-base-200: #191e24;
  --color-base-300: #15191e;
  --color-base-content: #a6adbb;
  --color-primary: var(--primary, oklch(65.69% 0.196 275.75));
  --color-primary-content: var(--onPrimary, #050617);
  --color-secondary: var(--secondary, oklch(74.8% 0.26 342.55));
  --color-secondary-content: var(--onSecondary, #190211);
  --color-accent: var(--tertiary, oklch(74.51% 0.167 183.61));
  --color-accent-content: var(--onTertiary, #000e0c);
  --color-neutral: var(--surface, #2a323c);
  --color-neutral-content: var(--onSurface, #a6adbb);
  --color-info: #00bafe;
  --color-info-content: #042e49;
  --color-success: #00d390;
  --color-success-content: #004c39;
  --color-warning: #fcb700;
  --color-warning-content: #793205;
  --color-error: #ff637d;
  --color-error-content: #4d0218;
  --color-backend-online: #6ea68e;
  --radius-selector: 1rem;
  --radius-field: 0.5rem;
  --radius-box: 1rem;
  --line-width: 1px;
  --depth: 0;
  --noise: 0;
  --size-selector: 0.25rem;
  --size-field: 0.25rem;
  --theme-node0: #55a57d;
  --theme-node1: #ffc504;
  --theme-node2: #f4606c;
  --theme-tone0: #55a57d;
  --theme-tone1: #ffc504;
  --theme-tone2: #f4606c;
  --theme-block0: #55a57d;
  --theme-block1: #ffc504;
  --theme-block2: #f4606c;
  --theme-tip-yellow: #ffc504;
  --theme-pill: #1b2127;
  --theme-meta: #848b97;
  --theme-protocol: #7f8591;
  --theme-count: #838b96;
  --theme-speed: #848b97;
  --theme-traffic: #848b97;
  --theme-selected-ink: #95a4ff;
}

:root[data-theme]:not([data-theme=system],[data-theme=light],[data-theme=dark]) {
  --background:var(--color-base-200);
  --panel:var(--color-base-100);
  --text:var(--color-base-content);
  --border:var(--color-base-300);
  --link:var(--theme-selected-ink,var(--color-primary));
  --upload:var(--theme-node1);
  --download:var(--theme-node0);
  --theme-active:color-mix(in srgb,var(--color-primary) 95%,transparent);
  --theme-active-text:var(--color-primary-content);
  --theme-hover:color-mix(in srgb,var(--text) 8%,var(--panel));
  --theme-press:color-mix(in srgb,var(--text) 12%,var(--panel));
  --theme-well:color-mix(in srgb,var(--panel) 50%,var(--background));
  --theme-divider:color-mix(in srgb,var(--text) 10%,var(--panel));
  --theme-section:var(--theme-protocol);
}
:root[data-theme=custom] {
  --theme-meta:color-mix(in oklab,var(--text) 61%,transparent);
  --theme-protocol:color-mix(in oklab,var(--text) 62%,transparent);
  --theme-count:var(--theme-meta);
  --theme-speed:var(--theme-meta);
  --theme-selected-ink:var(--color-primary);
  --theme-node0:light-dark(oklch(from var(--color-success) .55 c h),var(--color-success));
  --theme-node1:light-dark(oklch(from var(--color-warning) .57 c h),var(--color-warning));
  --theme-node2:light-dark(oklch(from var(--color-error) .584 c h),var(--color-error));
  --theme-tone0:light-dark(oklch(from var(--color-success) .53 c h),var(--color-success));
  --theme-tone1:light-dark(oklch(from var(--color-warning) .55 c h),var(--color-warning));
  --theme-tone2:light-dark(oklch(from var(--color-error) .564 c h),var(--color-error));
  --theme-block0:var(--color-success);
  --theme-block1:light-dark(oklch(from var(--color-warning) .74 c h),var(--color-warning));
  --theme-block2:light-dark(oklch(from var(--color-error) .6 c h),var(--color-error));
  --theme-tip-yellow:light-dark(oklch(from var(--color-warning) .78 c h),var(--color-warning));
  --theme-pill:light-dark(var(--background),color-mix(in srgb,var(--background) 40%,transparent));
}
:root[data-theme]:not([data-theme=system],[data-theme=light],[data-theme=dark]) :is(.px-card,.st-card,.ui-menu,.ui-modal,.log-item) {
  border-radius:var(--radius-box);
}
:root[data-theme]:not([data-theme=system],[data-theme=light],[data-theme=dark]) :is(.ui-select,.ui-input,.be-card input,.st-row input[type=text]) {
  border-width:var(--line-width);
  border-radius:var(--radius-field);
}
:root[data-theme]:not([data-theme=system],[data-theme=light],[data-theme=dark]) :is(.be-primary,.ui-confirm button,.st-row button:not(.ui-select)) {
  box-shadow:inset 0 calc(var(--depth)*2px) #ffffff24,inset 0 calc(var(--depth)*-2px) #0002;
}
"###),

];
