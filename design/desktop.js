'use strict';
const asset = path=>typeof resources==='undefined'?path:resources[path];
const $ = s => document.querySelector(s);
const root = $('#desktop');
const wallpapers = {prism:'棱镜',glacier:'冰川',flare:'焰心',mist:'青雾',frost:'初霜',linen:'暖砂'};
const palette = {鸢尾:'#ac9aff',冰川:'#83c8ff',单色:'#dadbe0',琥珀:'#ffbd73',蔷薇:'#ff94b4',薄荷:'#70d6bc'};
const providers = {
 文件管理器:['Flea','Thunar','Dolphin'], 终端:['foot','Alacritty','kitty'],
 面板:['Mote Panel','Ironbar','Waybar','关闭'],启动器:['Mote Launcher','Fuzzel','Wofi'],通知:['Mako','SwayNC']
};
const defaults=()=>Object.fromEntries(Object.entries(providers).map(([k,v])=>[k,v[0]]));
const apps={
 files:['文件管理器','files','wenjian guanliqi wjglq flea thunar dolphin'],
 settings:['系统设置','settings','shezhi xitong sz 外观 默认应用'],
 photos:['壁纸','photos','bizhi bz 图片 wallpaper'],
 terminal:['终端','terminal','zhongduan zd foot kitty'],
 store:['软件中心','store','ruanjian zhongxin rjzx 应用'],
 install:['安装系统','download','anzhuang az install'],
 lock:['锁屏','lock-symbolic','suoping sp'],
 login:['登录','mark','denglu dl'],
 boot:['引导菜单','mark','yindao boot']
};
const s={app:'files',panel:'',scene:'',folder:'主页',photo:'',tab:'外观',prefs:defaults(),accent:'鸢尾',wall:'prism',light:false,
 wifi:true,蓝牙:false,勿扰:false,volume:54,notices:['欢迎体验 Mote Linux。右上角打开应用菜单。'],software:new Set(),big:false,pos:null};
const newPlan=()=>({step:0,custom:false,disk:false,confirm:false,prefs:defaults(),zone:'上海',failed:false});
let plan=newPlan(),selected=0,timer,drag,restore;
const img=key=>{
 const mono=key.endsWith('-symbolic');
 const file=key==='mark'?'mark-grid':mono?key:'mote-'+key;
 return '<img class="'+(mono?'mono':'icon')+'" src="'+asset('assets/'+file+'.svg')+'" alt="">';
};
const wallUrl=k=>asset('assets/'+k+'.webp');
const btn=(id,label,cls='',attrs='')=>'<button type="button" data-do="'+id+'" class="'+cls+'" '+attrs+'>'+label+'</button>';
const press=v=>'aria-pressed="'+v+'"';
const line=(name,value)=>'<div class="line"><span>'+name+'</span>'+value+'</div>';
const select=(name,list,val)=>'<label class="line">'+name+'<select data-pref="'+name+'">'+list.map(v=>'<option '+(v===val?'selected':'')+'>'+v+'</option>').join('')+'</select></label>';
const choices=obj=>Object.entries(providers).map(([k,v])=>select(k,v,obj[k])).join('');
const notice=text=>s.notices.unshift(text);
const time=()=>new Date().toTimeString().slice(0,5);
function launch(id){
 s.panel='';s.scene='';s.big=false;s.pos=null;
 if(['login','lock','boot','install'].includes(id)){
   s.scene=id;
   if(id==='install')plan=newPlan();
 }else{
   s.app=id;
   if(id==='photos'){s.folder='图片';s.photo='';s.app='files'}
   if(id==='files'){s.folder='主页';s.photo=''}
 }
}
function chrome(){
 const top='<header class="top">'+btn('panel:apps',img('mark')+'Mote','brand')+
 '<small class="wide">LIVE　/　交互预览</small><span class="clock">'+time()+'</span><span class="spacer"></span>'+
 btn('open:install','安装 Mote')+btn('panel:notes',img('bell-symbolic')+(s.notices.length&&!s.勿扰?'<i class="badge"></i>':''),'','aria-label="通知"')+
 btn('panel:control',img('wifi-symbolic')+img('volume-symbolic')+'<span class="wide">86%</span>','','aria-label="控制中心"')+
 btn('panel:apps',img('menu-symbolic')+'应用','','aria-label="应用启动器"')+'</header>';
 const dock='<nav class="dock" aria-label="演示切换">'+btn('desktop','桌面')+
 ['files','settings','terminal','store'].map(id=>btn('open:'+id,img(apps[id][1])+'<span class="wide">'+apps[id][0]+'</span>',s.app===id||s.min===id?'running':'','aria-label="'+apps[id][0]+'"')).join('')+
 '<span class="spacer"></span><small class="wide">仅模拟 · 不读写真实设备</small>'+btn('open:boot','引导')+btn('open:login','登录')+btn('open:lock','锁屏')+'</nav>';
 return top+'<main>'+windowView()+panel()+'</main>'+dock;
}
function side(items,active,cmd){
 return '<aside>'+items.map(k=>btn(cmd+':'+k,k,'',press(active===k))).join('')+'</aside>';
}
function fileView(){
 const dirs=['主页','文档','下载','图片'];
 const docs={'文档':['欢迎使用 Mote','快捷键'],'下载':['Mote Design.zip']};
 let body='';
 if(s.photo){
   const isWall=Object.hasOwn(wallpapers,s.photo);
   body=btn('return','← '+s.folder,'outline')+'<h2>'+(isWall?wallpapers[s.photo]:s.photo)+'</h2>'+
   (isWall?'<img class="photo" alt="壁纸预览" src="'+wallUrl(s.photo)+'">'+btn('wall:'+s.photo,s.wall===s.photo?'已设为壁纸':'设为壁纸','primary'):
    '<p>'+({'快捷键':'Alt + Space 打开应用菜单，方向键选择，Enter 打开，Esc 返回。','欢迎使用 Mote':'这是本地演示文件。打开系统设置，试试六种主题色与默认应用。','Mote Design.zip':'示例压缩包 · 预览不会下载或解压文件。'})[s.photo]+'</p>');
 }else{
   const items=s.folder==='主页'?dirs.slice(1):s.folder==='图片'?Object.keys(wallpapers):docs[s.folder];
   body='<div class="row"><h2>'+s.folder+'</h2><small>'+items.length+' 项</small></div><div class="tiles">'+items.map(k=>{
     const wall=Object.hasOwn(wallpapers,k);
     return btn((dirs.includes(k)?'dir:':'view:')+k,(wall?'<img style="width:100%" alt="" src="'+wallUrl(k)+'">':img(dirs.includes(k)?'files':k.endsWith('zip')?'archive':'editor'))+(wall?wallpapers[k]:k));
   }).join('')+'</div>';
   if(s.folder==='主页')body+='<hr><small>最近打开</small>'+btn('view:欢迎使用 Mote',img('editor')+'欢迎使用 Mote')+btn('view:快捷键',img('editor')+'快捷键');
 }
 return '<div class="split">'+side(dirs,s.folder,'dir')+'<article>'+body+'</article></div>';
}
function settings(){
 const tabs=['外观','壁纸','默认应用','关于'];
 const body={
 '外观':line('浅色模式',btn('toggle:light',s.light?'开启':'关闭','outline',press(s.light)))+
 line('强调色 · '+s.accent,'<div class="group">'+Object.entries(palette).map(([k,v])=>btn('accent:'+k,'<i style="background:'+v+'"></i>','swatch',press(s.accent===k)+' aria-label="'+k+'" title="'+k+'"')).join('')+'</div>')+
 line('桌面背景',btn('tab:壁纸',wallpapers[s.wall]+' →','outline'))+
 '<p>Mote Display SC · 标题<br>系统中文字体 · 正文</p>',
 '壁纸':'<div class="walls">'+Object.entries(wallpapers).map(([k,v])=>btn('wall:'+k,'<img alt="" src="'+wallUrl(k)+'">'+v,'',press(k===s.wall))).join('')+'</div>',
 '默认应用':choices(s.prefs)+btn('resetPrefs','恢复推荐','outline')+'<p>仅模拟选择，不启动外部程序或替换本页演示顶栏。</p>',
 '关于':'<h1>Mote Linux</h1><p>Arch Linux / Wayland / Labwc</p><p>交互原型 · 重载即重置。不是已安装的操作系统。</p>'+btn('open:install','体验离线安装','primary')
 };
 return '<div class="split">'+side(tabs,s.tab,'tab')+'<article><h2>'+s.tab+'</h2><hr>'+body[s.tab]+'</article></div>';
}
function windowView(){
 if(!s.app)return '';
 const id=s.app;
 const title=id==='files'?s.prefs.文件管理器:id==='terminal'?s.prefs.终端:apps[id][0];
 const body=id==='files'?fileView():id==='settings'?settings():id==='terminal'?
 '<article><pre>mote@live ~ $ fastfetch\n\nOS      Mote Linux\nBase    Arch Linux\nWM      labwc\nShell   '+s.prefs.面板+'</pre><p>只读演示，不接受命令。</p></article>':
 '<article><h2>软件中心</h2><p>示例目录 · 仅改变演示状态</p>'+['Thunar','kitty','Restic','Vykar'].map(k=>line(k,k==='Vykar'?'<small>待验证</small>':btn('package:'+k,s.software.has(k)?'模拟移除':'模拟安装','outline'))).join('')+'</article>';
 return '<section class="window '+(s.big?'big':'')+'" aria-label="'+title+'"><div class="title">'+img(apps[id][1])+title+'<span class="spacer"></span>'+btn('min','−','','aria-label="最小化"')+btn('max','□','','aria-label="切换最大化"')+btn('close','×','','aria-label="关闭窗口"')+'</div>'+body+'</section>';
}
function results(q){
 const norm=t=>t.toLowerCase().replace(/\s+/g,'');
 return Object.keys(apps).filter(k=>norm(k+apps[k].join('')).includes(norm(q)));
}
function matches(q){
 return results(q).map((id,i)=>btn('open:'+id,img(apps[id][1])+apps[id][0],i===selected?'selected':'')).join('')||'<p>无匹配应用</p>';
}
function panel(){
 if(!s.panel)return '';
 const body={
 apps:'<h2>应用</h2><input type="search" aria-label="搜索应用" placeholder="中文、拼音或应用名"><div class="apps">'+matches('')+'</div>',
 notes:'<div class="row"><h2>通知</h2>'+btn('clear','清空')+'</div>'+(s.notices.map(n=>line(n,'')).join('')||'<p>没有新通知</p>'),
 control:'<h2>控制中心</h2><small>状态均为模拟值</small>'+['wifi','蓝牙','勿扰'].map(k=>line(k==='wifi'?'Wi-Fi':k,btn('toggle:'+k,s[k]?'开启':'关闭','outline',press(s[k])))).join('')+
 '<label class="line">音量 <input type="range" min="0" max="100" value="'+s.volume+'"><output>'+s.volume+'%</output></label><hr>'+btn('open:settings','设置','outline')+btn('open:lock','锁屏')+btn('open:login','退出登录')
 };
 return '<section class="popup" aria-label="快捷面板">'+body[s.panel]+'</section>';
}
const steps=['安装方式','语言与地区','桌面组件','目标磁盘','本地账户','确认计划','部署演示','模拟完成'];
function wizard(){
 const n=plan.step;
 const disk='虚拟磁盘 A · 64 GiB · 空白';
 const components=Object.values(plan.prefs).join(' / ');
 const content=[
 '<p>从 Live USB 只读镜像部署，不需要联网。</p>'+btn('quick','快速安装','',press(!plan.custom))+btn('custom','自定义','',press(plan.custom)),
 line('语言','简体中文')+line('键盘','US')+select('时区',['上海','东京','UTC'],plan.zone),
 plan.custom?choices(plan.prefs):'<p>推荐组合 · 镜像内置</p><p>'+components+'</p>',
 '<label class="line"><span>'+disk+'</span><input type="radio" name="target" '+(plan.disk?'checked':'')+'></label>'+line('虚拟磁盘 B · 有数据','不可选')+line('Live USB · 安装介质','不可选')+line('未知设备','不可选'),
 line('用户','mote')+line('计算机名','mote-pc')+'<p>仅展示示例账户，不收集密码。</p>',
 '<p>'+disk+'<br>GPT / EFI / ext4 · systemd-boot<br>mote@mote-pc · '+plan.zone+'<br>'+components+'</p><label><input type="checkbox" name="approve" '+(plan.confirm?'checked':'')+'> 已核对虚拟目标，继续模拟</label>',
 plan.failed?'<p>模拟介质校验失败。已停止，不执行写入，不切换在线安装。</p>':'<p>模拟校验 → 离线展开 → 创建账户 → 写入引导</p>'+btn('fail','模拟校验失败','outline'),
 '<p>演示结束，没有对设备做任何修改。</p>'
 ];
 const nextLabel=['下一步','下一步','下一步','下一步','下一步','开始模拟','演示成功路径','返回桌面'][n];
 return '<section class="wizard"><div class="foot"><b>Mote Linux　/　离线安装</b>'+btn('quit','退出演示')+'</div><div class="steps"><div style="width:'+((n+1)*100/steps.length)+'%"></div></div><article><small>0'+(n+1)+' / 08　·　虚拟数据，不写入磁盘</small><h1>'+steps[n]+'</h1>'+content[n]+'</article><div class="foot">'+btn('back',n?'上一步':'继续试用','outline',n>=6?'disabled':'')+(plan.failed?btn('quit','返回桌面','primary'):btn('next',nextLabel,'primary',allowed()?'':'disabled'))+'</div></section>';
}
function allowed(){return !plan.failed&&(plan.step<3||plan.disk)&&(plan.step<5||plan.confirm)}
function saver(){
 const nodes=Array.from({length:11},()=>'<i></i>').join('');
 return '<div class="stage lock saver"><div class="saver-frame">'+
 '<span class="saver-corner tl"></span><span class="saver-corner br"></span>'+
 '<span class="saver-grid" aria-hidden="true">'+'<i></i>'.repeat(9)+'</span>'+
 '<span class="saver-label">MOTE LINUX / IDLE</span>'+
 '<div class="saver-center">'+
 '<svg class="saver-mark" viewBox="0 0 32 32" aria-hidden="true"><path fill="#70d6bc" fill-rule="evenodd" d="M8 4H24L32 16 24 28H8L0 16Z M7 10H11L16 15 21 10H25V22H21V16L16 21 11 16V22H7Z"/></svg>'+
 '<small class="saver-brand">MOTE LINUX</small>'+
 '<h1>'+time()+'</h1>'+
 '<div class="saver-nodes" aria-hidden="true">'+nodes+'</div>'+
 '<p class="saver-hint">按任意键或移动鼠标返回</p>'+
 '<p class="saver-note">仅模拟 · 不保护真实设备</p>'+
 btn('quit','模拟解锁','primary')+
 '</div></div></div>';
}
function boot(){
 const nodes=Array.from({length:11},()=>'<i></i>').join('');
 return '<div class="stage boot"><div class="saver-frame">'+
 '<span class="saver-corner tl"></span><span class="saver-corner br"></span>'+
 '<span class="saver-grid" aria-hidden="true">'+'<i></i>'.repeat(9)+'</span>'+
 '<span class="saver-label">MOTE LINUX / BOOT</span>'+
 '<div class="saver-center">'+
 '<svg class="boot-mark" viewBox="0 0 32 32" aria-hidden="true"><path fill="#70d6bc" fill-rule="evenodd" d="M8 4H24L32 16 24 28H8L0 16Z M7 10H11L16 15 21 10H25V22H21V16L16 21 11 16V22H7Z"/></svg>'+
 '<h1 class="boot-word">Mote Linux</h1>'+
 '<div class="saver-nodes" aria-hidden="true">'+nodes+'</div>'+
 '<p class="boot-meta">UEFI · 引导预览</p>'+
 '<div class="boot-actions">'+btn('live','启动 Live 桌面','primary')+btn('rescue','救援模式说明','outline')+'</div>'+
 '</div></div></div>';
}
function scene(){
 const login=s.scene==='login';
 if(s.scene==='lock')return saver();
 if(s.scene==='boot')return boot();
 const card=s.scene==='rescue'?'<h2>救援模式</h2><p>这里仅说明恢复入口，不打开终端或修改设备。</p>'+btn('open:boot','返回引导菜单','primary'):
 '<h1>'+(login?'Mote Linux':time())+'</h1><p>'+(login?'mote　/　Wayland':'已锁定 · 仅演示，不保护真实设备')+'</p>'+btn('quit',login?'模拟登录':'模拟解锁','primary')+(login?btn('open:boot','引导菜单'):'');
 return '<div class="stage '+s.scene+'">'+(s.scene==='install'?wizard():'<section class="card">'+card+'</section>')+'</div>';
}
function act(cmd){
 const [k,v]=cmd.split(':');
 switch(k){
 case 'open':
  if(v===s.min&&!s.app){s.app=v;s.min='';s.panel='';break}
  if(['files','settings','store','terminal','photos'].includes(v))s.min='';
  launch(v);break;
 case 'rescue':s.scene='rescue';break;
 case 'panel':s.panel=s.panel===v?'':v;selected=0;break;
 case 'desktop':case 'min':s.min=s.app||s.min;s.app='';s.panel='';break;
 case 'close':s.min='';s.app='';s.panel='';break;
 case 'max':s.big=!s.big;break;
 case 'tab':s.tab=v;break;
 case 'dir':s.folder=v;s.photo='';break;
 case 'view':s.photo=v;break;
 case 'return':s.photo='';break;
 case 'toggle':s[v]=!s[v];break;
 case 'accent':s.accent=v;break;
 case 'wall':s.wall=v;notice('壁纸已切换为'+wallpapers[v]);break;
 case 'clear':s.notices=[];break;
 case 'package':if(s.software.has(v))s.software.delete(v);else s.software.add(v);notice(v+' 已模拟'+(s.software.has(v)?'安装':'移除'));break;
 case 'resetPrefs':s.prefs=defaults();break;
 case 'custom':case 'quick':plan.custom=k==='custom';plan.prefs=defaults();plan.confirm=false;break;
 case 'back':if(plan.step>=6)return;if(plan.step)plan.step--;else s.scene='';
 if(plan.step<3)plan.disk=false;
 plan.confirm=false;break;
 case 'fail':plan.failed=true;break;
 case 'next':if(!allowed())return;if(plan.step<7){plan.step++;break}
 case 'live':case 'quit':if(k==='live'){s.app='';s.min=''}s.scene='';plan=newPlan();break;
 }
 render();
}
function position(x,y){
 const w=$('.window'),area=$('main');
 if(!w||s.big||innerWidth<=850)return;
 const left=Math.max(0,Math.min(area.clientWidth-w.offsetWidth,x));
 const top=Math.max(0,Math.min(area.clientHeight-w.offsetHeight,y));
 w.style.left=left+'px';w.style.top=top+'px';s.pos=[left,top];
}
function render(){
 const active=document.activeElement?.dataset?.do;
 document.documentElement.classList.toggle('light',s.light);
 root.style.setProperty('--accent',palette[s.accent]);
 root.style.setProperty('--wall','url('+wallUrl(s.wall)+')');
 root.innerHTML=s.scene?scene():chrome();
 if(!s.scene&&s.pos)position(...s.pos);
 if(s.panel==='apps')$('.apps').previousElementSibling.focus();
 else if(s.scene){
  const field=$('.stage input')||$('.stage select')||$('.stage .primary:not(:disabled)')||$('.stage button');
  field?.focus({preventScroll:true});
 }
 else if(active)root.querySelector('[data-do="'+active+'"]')?.focus();
 clearTimeout(timer);
 if($('.clock')||$('.lock h1'))timer=setTimeout(function tick(){
  const el=$('.clock')||$('.lock h1');
  if(el){el.textContent=time();timer=setTimeout(tick,60000-Date.now()%60000)}
 },60000-Date.now()%60000);
}
root.addEventListener('click',e=>{
 const b=e.target.closest('button[data-do]');
 if(s.panel&&!e.target.closest('.popup')&&!b?.dataset.do.startsWith('panel:'))s.panel='';
 if(b&&!b.disabled){
  if(b.dataset.do.startsWith('panel:'))restore=b.dataset.do;
  act(b.dataset.do);
 }else if(!s.panel&&$('.popup'))render();
});
root.addEventListener('input',e=>{
 const t=e.target;
 if(t.type==='search'){selected=0;$('.apps').innerHTML=matches(t.value)}
 if(t.type==='range'){s.volume=Number(t.value);$('output').textContent=s.volume+'%'}
});
root.addEventListener('change',e=>{
 const t=e.target,k=t.dataset.pref;
 if(k){
  if(k==='时区')plan.zone=t.value;
  else (s.scene==='install'?plan:s).prefs[k]=t.value;
  plan.confirm=false;
 }
 if(t.name==='target'||t.name==='approve'){
  if(t.name==='target'){plan.disk=t.checked;plan.confirm=false}else plan.confirm=t.checked;
  $('button[data-do="next"]').disabled=!allowed();
 }
});
document.addEventListener('keydown',e=>{
 if(e.isComposing)return;
 if(e.key==='Escape'){
  if(s.scene==='install')act('quit');
  else if(s.panel){s.panel='';render();root.querySelector('[data-do="'+restore+'"]')?.focus()}
  else if(!s.scene&&s.app==='files'&&s.photo)act('return');
  return;
 }
 if(!s.scene&&e.altKey&&e.code==='Space'){e.preventDefault();restore='panel:apps';act('panel:apps');return}
 if(e.target.type!=='search'||!['ArrowDown','ArrowUp','Enter'].includes(e.key))return;
 const ids=results(e.target.value);if(!ids.length)return;
 e.preventDefault();
 if(e.key==='Enter'){act('open:'+ids[selected]);return}
 selected=(selected+(e.key==='ArrowDown'?1:-1)+ids.length)%ids.length;
 $('.apps').innerHTML=matches(e.target.value);$('.selected').scrollIntoView({block:'nearest'});
});
root.addEventListener('pointerdown',e=>{
 if(!e.target.closest('.title')||e.target.closest('button')||s.big||innerWidth<=850||e.button!==0)return;
 const w=$('.window');drag=[e.clientX-w.offsetLeft,e.clientY-w.offsetTop];root.setPointerCapture(e.pointerId);
});
root.addEventListener('pointermove',e=>{if(drag)position(e.clientX-drag[0],e.clientY-drag[1])});
root.addEventListener('lostpointercapture',()=>drag=null);
window.addEventListener('resize',()=>{if(s.pos)position(...s.pos)});
render();
