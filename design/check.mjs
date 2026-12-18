const {parseHTML}=await import(process.env.MOTE_TEST_DOM || 'linkedom')
import fs from 'node:fs'
import vm from 'node:vm'
import assert from 'node:assert/strict'
const portable=process.argv.includes('--portable')
const html=fs.readFileSync(portable?'Mote-Grid.html':'index.html','utf8')
const {document,window}=parseHTML(html)
const ctx={document,window,innerWidth:1200,setTimeout:()=>1,clearTimeout:()=>{}}
vm.runInNewContext(portable?document.querySelector('script').textContent:fs.readFileSync('desktop.js','utf8'),ctx)
const find=q=>document.querySelector(q)
const button=id=>find('[data-do="'+id+'"]')
const click=id=>{
 assert(button(id),id)
 assert(!button(id).disabled,id)
 button(id).click()
 for(const img of document.querySelectorAll('img')){
  const src=img.getAttribute('src')
  assert(portable?src.startsWith('data:image/'):fs.existsSync(src),id+' image')
 }
}
click('dir:下载');click('min');click('open:files')
assert(find('article h2').textContent==='下载')
click('max');assert(find('.big'));click('max')
click('panel:apps')
let input=find('input')
for(let q of ['文件','wenjian','wjglq','Flea','<script>']){
 input.value=q;input.dispatchEvent(new window.Event('input',{bubbles:true}))
 assert.equal(find('.apps').children.length,1)
 assert(!find('.apps script'))
}
click('panel:apps')
for(const c of ['dir:图片','view:mist','wall:mist','return','open:settings','accent:薄荷','toggle:light','tab:壁纸','tab:默认应用','resetPrefs','panel:control','toggle:wifi'])click(c)
click('open:lock')
assert.equal(document.querySelectorAll('.saver-nodes i').length,11)
assert(find('.saver h1').textContent.length===5)
click('quit')
click('open:boot')
assert.equal(document.querySelectorAll('.boot .saver-nodes i').length,11)
assert(find('.boot-word').textContent==='Mote Linux')
for(const c of ['rescue','open:boot','live','open:login','quit','open:store','package:kitty','panel:notes','clear','open:install','custom','next','next','next'])click(c)
function check(name){let t=find('[name="'+name+'"]');t.checked=true;t.dispatchEvent(new window.Event('change',{bubbles:true}))}
assert(button('next').disabled)
check('target');click('next');click('next');assert(button('next').disabled)
check('approve');click('back');click('next');assert(button('next').disabled)
check('approve');click('next');click('fail');assert(!button('next'));click('quit')
click('open:install');click('next');click('next');click('next');check('target');click('next');click('next');check('approve');click('next');click('next');click('next')
assert(find('.top'))
console.log('PASS')
