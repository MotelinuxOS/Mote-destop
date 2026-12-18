// Portable offline review artifact; no server or runtime dependencies.
import {readFileSync,writeFileSync,readdirSync} from 'node:fs';
const read = file => readFileSync(new URL(file,import.meta.url),'utf8');
const assets = {};
for(const file of readdirSync(new URL('assets/',import.meta.url))){
 const type={svg:'image/svg+xml',webp:'image/webp',ttf:'font/ttf'}[file.split('.').pop()];
 if(type)assets['assets/'+file]='data:'+type+';base64,'+readFileSync(new URL('assets/'+file,import.meta.url)).toString('base64');
}
const css=read('grid.css').replace(/url\((assets\/[^)]+)\)/g,(_,path)=>{
 if(!assets[path])throw Error(path);
 return 'url('+assets[path]+')';
});
const js=read('desktop.js');
const notices=[read('../MOTE-LICENSE.txt'),read('assets/MIT-legacy.txt')].join('\n');
const html=read('index.html')
 .replace('href="assets/mark-grid.svg"',()=> 'href="'+assets['assets/mark-grid.svg']+'"')
 .replace('<link rel="stylesheet" href="grid.css">',()=>'<style>'+css+'</style>')
 .replace('<script src="desktop.js"></script>',()=>'<script>const resources='+JSON.stringify(assets)+';\n'+js+'</script>')
 .replace('</body>',()=>'<template id="licenses">'+notices.replaceAll('&','&amp;').replaceAll('<','&lt;')+'</template></body>');
writeFileSync(new URL('Mote-Grid.html',import.meta.url),html);
