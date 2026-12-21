// Оригинальные иллюстрации для демонстрационной библиотеки.
function art(index, wide = false, panel = false) {
  const i = index % 12;
  let seed = 31 + index;
  const r = () => (seed = seed * 16807 % 2147483647) / 2147483647;
  const many = (count, draw) => Array.from({length:count}, (_,n)=>draw(n)).join('');
  const ink = '#121522', paper = '#fff4dc';
  const [sky, base, sun, dark, light, title] = [
    ['#abbac6','#fff4e8','#ed3831','#151522','#fff7ee','雪の駅'],
    ['#035486','#7cddf2','#fffcde','#092942','#ffffff','夏の海'],
    ['#241924','#f68a38','#ffd581','#1b141b','#ffdf92','神の門'],
    ['#25245f','#f96b9c','#83f9fe','#101130','#9bfffa','夜行線'],
    ['#052f38','#35a795','#ff6336','#092b34','#fff5c4','水の夢'],
    ['#e69f95','#ffe8c7','#fffadb','#552433','#a6263b','花見'],
    ['#0c1735','#4977b8','#f2ece3','#11172d','#e5edff','月影'],
    ['#c43c21','#ffb34b','#faebe0','#1c1821','#fff6d8','残響'],
    ['#b9d2c0','#ffedb1','#ec6238','#123b38','#133a37','森の声'],
    ['#3e252c','#cd554e','#f4bc84','#220f22','#ffddab','東京'],
    ['#211d3f','#9475af','#faad65','#14132a','#ffe2af','北風'],
    ['#004865','#d2ddd8','#fec263','#162539','#fff7d6','雨音']
  ][i];
  const key = `${index}-${+wide}-${+panel}`;
  const path = (d,c=dark,extra='')=>`<path d="${d}" fill="${c}" ${extra}/>`;
  const line = (d,c=dark,w=1)=>path(d,'none',`stroke="${c}" stroke-width="${w}"`);
  const dot = (x,y,r,c)=>`<circle cx="${x}" cy="${y}" r="${r}" fill="${c}"/>`;
  const box = (x,y,w,h,c)=>`<rect x="${x}" y="${y}" width="${w}" height="${h}" fill="${c}"/>`;
  const group = (transform,content)=>`<g transform="${transform}">${content}</g>`;
  const layer = (opacity,content)=>`<g opacity="${opacity}">${content}</g>`;
  const birds = (x,y)=>many(8,()=>group(`translate(${x+r()*112},${y+r()*75}) scale(${.35+r()}) rotate(${r()*45-24})`,path('M-9 -4Q-2 -3 0 1Q3 -5 11 -6Q4 -3 0 4Q-3 -1 -9 -4')));
  const hills = (height,variation)=>{
    let y=height;
    return path('M-500 530V'+height+many(261,n=>{
      y+=(r()-.5)*variation+(height-y)*.065;
      return ` L${n*4-500} ${y}`;
    })+'V530Z');
  };
  const grove = (y)=>many(60,()=>group(`translate(${r()*470-60} ${y+r()*55}) scale(${.4+r()*1.3})`,path('M0 -53L-6 -28L-3 -30L-11 -12L-6 -15L-14 4H13L8 -12L12 -9L4 -30L6 -28Z')));
  const clouds = ()=>many(18,()=>{
    const x=r()*520-110, y=130+r()*150, size=r()*32+4;
    return layer(.4+r()*.55,many(16,()=>dot(x+r()*120,y+r()*24,size*r()+4,light))+box(x-30,y+26,205,1.6,light));
  });
  const city = y=>many(17,n=>{
    const x=n*24-16, top=y+r()*155;
    return box(x,top,27,440,dark)+box(x+7,top-7,11,9,dark)+box(x+9,top-r()*32,1,39,dark)+
      many(14,k=>many(3,j=>r()>.45?layer(.2+r()*.8,box(x+j*7+3,top+5+9*k,4,r()>.6?5:2,r()>.66?base:light)):''));
  });
  const pole = (x,y,s)=>group(`translate(${x} ${y}) scale(${s}) rotate(3)`,
    box(-5,-21,10,440,dark)+box(-40,0,80,4,dark)+box(-27,21,54,4,dark)+box(6,47,18,28,dark)+
    many(5,n=>box(-33+n*16,-7,5,10,dark)+line(`M-660 -190 Q-160 ${130+n*45} ${-31+n*16} -6Q150 ${98-n*23} 480 -100`,dark,1.5))+
    line('M-36 2L0 22L36 2M-22 23L0 43L22 23',dark,2));
  const petals = (count,color)=>many(count,()=>group(`translate(${r()*700-250} ${r()*490}) rotate(${r()*360}) scale(${r()*.95+.16})`,path('M0 0Q-6 -7 4 -17L6 -13L10 -16Q12 -5 0 0',color)));
  const scarf = path('M105 310Q-28 390 -139 301T-420 301Q-209 315 -136 356T130 338Z',sun)+path('M193 290Q30 408 -69 398Q-170 391 -220 347Q-103 466 40 403L181 320Z','#b21a2a');
  const figure = path('M-23 530Q-9 412 87 355L141 306L210 342Q303 369 354 504Z')+
    path('M146 124Q241 101 256 186L254 201L276 230L263 236L264 249L256 255L260 260L255 267Q255 286 241 285L214 281L199 342L117 300Z','#fce0cb')+
    path('M216 280L181 263L208 303Z','#cf8c7c')+
    path('M201 149Q173 214 216 277Q180 267 169 225Q177 303 201 310Q143 291 141 234Q143 284 168 317Q90 301 89 242Q34 319 -59 261Q26 287 55 215Q12 276 -33 232Q44 242 55 169Q67 87 156 86Q236 68 270 163L267 202L246 145Q247 188 258 218Q228 202 215 143Q206 216 235 240Q201 224 201 149Z')+
    many(19,n=>line(`M${193+n} ${91+n}Q${66+n} ${32+n*6} ${41-n} ${158+n*4} Q${-3-n*3} ${212+n*4} -121 ${127+n*3}`,dark,r()*4))+
    many(9,n=>line(`M${179+n*4} 105Q${155+n*6} ${198+n} ${189+n*5} ${260+n*4}`,dark,r()*2))+
    path('M224 205L252 203L255 198L250 207L244 217L239 217L234 208Z')+dot(243,209,2,'white')+
    line('M228 192L249 189M249 249L264 248M233 220L240 219',dark,1.5)+
    path('M91 267L116 301L223 327L229 358L96 326Z',ink)+
    path('M87 272Q137 299 211 299Q229 322 218 338L254 368Q192 361 143 384L49 346L74 318Z',sun)+
    path('M74 318Q157 347 210 323Q120 341 82 303ZM114 353L213 338L145 369Z','#b2212b')+
    path('M71 360L140 401L79 386L131 493L97 462Z M255 377L221 396L284 382L264 437L309 395Z','#363544')+
    line('M63 363L158 457M250 381L209 492','#645662',2);
  const fish = (x,y,angle,c)=>group(`translate(${x} ${y}) rotate(${angle})`,
    path('M0 0Q-14 58 38 118Q74 133 73 180Q68 159 47 153Q53 174 37 191Q44 134 26 127Q-30 62 -32 25Z',paper)+
    path('M-26 39Q-68 52 -55 85Q-29 72 -26 39M3 23Q46 32 39 72Q6 66 3 23',paper)+
    path('M-22 -29C-55 -10 -25 69 22 106C48 125 50 124 35 99C-3 40 34 -26 -22 -29',c)+
    path('M-29 4Q-22 17 6 7L5 30Q-13 21 -29 28M-13 58L6 42L14 70L4 83',paper)+
    dot(-32,-8,3,ink)+dot(-3,-14,3,ink));
  let content='';
  if(i===0 || i===7){
    content=dot(188,181,125,sun)+layer(.2,hills(328,13))+layer(.45,hills(393,11))+birds(-79,101)+scarf+figure+
      many(230,()=>dot(r()*640-220,r()*490,r()**3*3+.5,paper));
  } else if(i===1 || i===11){
    content=clouds()+birds(118,62)+layer(.5,hills(297,8))+box(-400,308,850,180,sky)+
      many(115,()=>box(r()*530-150,310+r()*90,r()*55,r()*2,light))+pole(71,116,1.2)+pole(202,272,.49)+pole(255,319,.27)+
      path('M-500 342L365 406V510H-500Z')+line('M-450 259L394 384M-450 276L394 389',dark,4)+many(12,n=>box(n*44-64,315+n*6,6,100,dark));
  } else if(i===3 || i===9){
    content=dot(213,154,98,sun)+many(13,n=>box(45,178+n*7,285,n*.45,base))+layer(.46,city(153))+city(221)+pole(57,116,1.05)+
      path('M-50 490L182 338H196L395 490Z')+many(12,n=>line(`M${n*32} 490L${181+n} 338`,base,r()*2));
  } else if(i===4 || i===10){
    content=many(8,()=>group(`translate(${r()*500-70} ${r()*500}) scale(1 .63)`,many(5,n=>layer(.46,line(`M-${52+n*10} 0a${52+n*10} ${52+n*10} 0 1 1 0 1`,paper,1)))))+
      fish(105,116,-20,sun)+fish(259,364,154,'#222335')+petals(38,paper);
  } else {
    content=dot(177,190,114,sun)+layer(.32,hills(256,23))+layer(.54,hills(300,9))+layer(.73,grove(349))+hills(375,9)+grove(407)+birds(10,121);
    if(i===2 || i===8) content+=path('M28 191Q176 212 333 191L323 207Q177 228 38 207ZM48 233H311V241H48ZM83 215H100L95 389H70ZM255 215H272L285 389H260ZM169 212H189V236H169Z')+path('M164 328L186 328L230 480H125Z',base)+many(16,n=>box(153-n*2.5,354+n*9,45+n*5,5,dark));
    else content+=path('M-23 33Q39 96 186 77L242 44L193 83L331 109L177 93L61 98L-23 221Z')+many(27,()=>{
      const x=r()*354,y=65+r()*79;
      return many(20,()=>dot(x+r()*36,y-r()*80,r()*6,r()>.45?base:light));
    })+petals(92,light);
  }
  const lettering = panel||wide?'':`<g fill="${light}" text-anchor="middle" font-family="Noto Serif CJK JP, Yu Mincho, serif" font-weight="900">
    ${i%3===0||i===4?Array.from(title,(ch,n)=>`<text x="${i===4?304:46}" y="${70+n*53}" font-size="54">${ch}</text>`).join(''):`<text x="180" y="98" font-size="76" letter-spacing="8">${title}</text>`}
    <text x="182" y="452" font-size="11" letter-spacing="5" fill="white" font-family="serif">S U M I  /  ${String(index+1).padStart(2,'0')}</text></g>`;
  return `<svg class="art" xmlns="http://www.w3.org/2000/svg" viewBox="${wide?'-400 0 760 480':'0 0 360 480'}" preserveAspectRatio="xMidYMid slice" aria-hidden="true">
    <defs><linearGradient id="bg${key}" x2="0" y2="1"><stop stop-color="${sky}"/><stop offset=".72" stop-color="${base}"/></linearGradient></defs>
    ${box(-500,0,950,490,`url(#bg${key})`)}${content}${lettering}</svg>`;
}
