const $=s=>document.querySelector(s)
const c=$('canvas').getContext('2d'), slider=$('input')
c.scale(2,2)
const orange='#ff9255',mint='#78e8cf',white='#f6f2e7',steel='#8baaba',dark='#102637'
const {sin,cos,PI}=Math, tau=2*PI
const fmt=n=>n.toLocaleString('es-ES',{maximumFractionDigits:2})
function line(x,y,X,Y,w=2,color=steel){
 c.beginPath();c.moveTo(x,y);c.lineTo(X,Y);c.strokeStyle=color;c.lineWidth=w;c.stroke()
}
function disk(x,y,r,color){
 c.beginPath();c.arc(x,y,r,0,tau);c.fillStyle=color;c.fill()
}
function box(x,y,w,h,color,r=5){
 c.beginPath();c.roundRect(x,y,w,h,r);c.fillStyle=color;c.fill()
}
function label(x,y,s,color=white){
 c.fillStyle=color;c.font='bold 19px Segoe UI';c.textAlign='center';c.fillText(s,x,y)
}
function hub(x,y){
 disk(x,y,17,white);disk(x,y,10,dark);disk(x,y,4,steel)
}
function gear(x,n,a,color){
 const r=n*3.6
 c.save();c.translate(x,156);c.rotate(a)
 for(let i=0;i<n;i++){
  c.rotate(tau/n);box(r-9,-5,15,10,color,2)
 }
 disk(0,0,r-6,color);disk(0,0,r-15,dark)
 for(let i=0;i<6;i++){
  c.rotate(PI/3);line(0,0,r-10,0,10,color)
 }
 disk(r-12,0,5,white);hub(0,0);c.restore()
}
const scenes={
 palanca(t,v){
  const a=-.2+.2*sin(t*2),r=v*10,x=115+r*cos(a),y=202+r*sin(a)
  c.beginPath();c.arc(115,202,r,-.4,0);c.strokeStyle=mint;c.lineWidth=4;c.stroke()
  c.save();c.translate(115,202);c.rotate(a)
  line(0,0,r,0,26,steel);line(0,0,r,0,12,white)
  box(r-65,-18,78,36,orange,10)
  disk(0,0,47,white);disk(0,0,37,steel)
  c.beginPath()
  for(let i=0;i<6;i++)c.lineTo(30*cos(i*PI/3),30*sin(i*PI/3))
  c.closePath();c.fillStyle=dark;c.fill();disk(0,0,12,steel)
  c.restore()
  // Force follows the normal to the handle.
  c.save();c.translate(x,y);c.rotate(a)
  line(0,0,0,75,5,orange);line(-12,60,0,75,5,orange);line(12,60,0,75,5,orange);c.restore()
  label(x-52*sin(a)+42,y+52*cos(a),'100 N',orange)
  label(115,283,'Tuerca');label(220,40,'Brazo · '+v+' cm',mint)
  return 'Par  '+v+' N·m'
 },
 motor(t,v){
  const a=t*tau*v/3600,phase=Math.floor(a/PI)%4
  const x=320+45*sin(a),y=218-45*cos(a),p=y-Math.sqrt(110**2-(x-320)**2)
  const color=[mint,orange,orange,steel][phase]
  box(260,20,120,168,steel);box(270,30,100,158,dark,0)
  box(270,30,100,p-45,color,0)
  for(const i of [-1,1]){
   const open=phase===(i<0?0:3)?10:0
   line(320+i*28,5,320+i*28,30+open,6,white)
   line(303+i*28,30+open,337+i*28,30+open,6,white)
  }
  disk(320,218,63,steel);disk(320,218,54,dark)
  line(320,218,x,y,24,orange);hub(320,218)
  line(320,p,x,y,18,white);line(320,p,x,y,7,steel)
  box(271,p-16,98,36,white);line(271,p-7,369,p-7,4,steel)
  hub(320,p);disk(x,y,12,orange);disk(x,y,5,dark)
  line(182,p,258,p);label(133,p+6,'Pistón')
  line((320+x)/2+10,(p+y)/2,458,(p+y)/2);label(506,(p+y)/2+6,'Biela')
  line(383,236,456,236);label(522,242,'Cigüeñal')
  label(320,308,(phase+1)+' · '+['Admisión','Compresión','Expansión','Escape'][phase],color)
  return v/2+' impulsos/min'
 },
 cambio(t,v){
  const a=t*PI,left=320-v*3.6
  gear(left,12,a,orange);gear(363.2,v,PI+(PI-12*a)/v,mint)
  label(100,50,'Entrada',orange);label(100,78,'30 rpm')
  label(542,50,'Salida',mint);label(542,78,fmt(360/v)+' rpm')
  label(320,310,'Relación  '+fmt(v/12)+' a 1')
  return 'Par de salida × '+fmt(v/12)
 },
 rueda(t,v){
  const a=t%5*tau/5,r=v*.92,x=88+r*a,y=245-r
  line(30,248,610,248,4);line(88,248,x,248,7,mint)
  disk(x,y,r,white);disk(x,y,r-5,dark);disk(x,y,r*.72,steel);disk(x,y,r*.59,dark)
  for(let i=0;i<8;i++)line(x,y,x+r*.65*cos(a+i*PI/4),y+r*.65*sin(a+i*PI/4),7,steel)
  hub(x,y);disk(x-r*sin(a),y+r*cos(a),9,orange)
  label(320,45,'Giro  '+Math.floor(a*180/PI)+'°')
  label(320,289,fmt(a*v/100)+' m recorridos',mint)
  return fmt(PI*v/100)+' m/vuelta'
 },
 freno(t,v){
  const u=v/3.6,T=u/5,s=Math.min(t%(T+2),T),speed=u-5*s,d=u*s-2.5*s*s,x=80+d*7.5
  label(110,48,'Energía cinética');box(212,33,380,16,'#385566')
  if(speed>0)box(212,33,380*(speed/u)**2,16,orange)
  line(30,221,610,221,4)
  for(let i=0;i<=60;i+=10){
   line(80+i*7.5,222,80+i*7.5,237);label(80+i*7.5,262,i+' m',steel)
  }
  line(80,221,x,221,6,mint)
  box(x-41,152,69,39,orange,15);box(x-32,158,51,24,dark,8)
  box(x-58,177,116,29,orange,10);box(x+42,181,16,8,white)
  for(const X of [x-34,x+34]){
   disk(X,204,17,dark);disk(X,204,10,steel);disk(X,204,5,dark)
  }
  label(x,133,Math.round(speed*3.6)+' km/h')
  label(320,302,'Recorrido  '+fmt(d)+' m',mint)
  return 'Frenada  '+fmt(u*u/10)+' m'
 },
 suspension(t,v){
  const z=v/100,w=Math.sqrt(1-z*z),s=t%6*6
  const y=95+55*Math.exp(-z*s)*sin(w*s)/w
  c.setLineDash([8,7]);line(50,95,590,95);c.setLineDash([])
  box(156,y-15,328,30,orange)
  for(let i=0;i<14;i++){
   const X=j=>j===0||j===14?260:260+(j%2?34:-34)
   line(X(i),y+15+(219-y)*i/14,X(i+1),y+15+(219-y)*(i+1)/14,5,mint)
  }
  line(388,y+15,388,233,10,white);box(369,178,38,61,steel)
  box(190,234,264,16,white)
  label(320,y-25,'Carrocería',orange);label(248,286,'Muelle',mint);label(413,286,'Amortiguador')
  return v===0?'Sin pérdidas':v+' % del valor crítico'
 }
}
let time=0,last=0,playing=!matchMedia('(prefers-reduced-motion: reduce)').matches
function draw(){
 c.clearRect(0,0,640,320)
 $('strong').textContent=scenes[document.body.id](time,+slider.value)
 $('output').textContent=slider.value+' '+slider.dataset.unit
 $('#play').textContent=playing?'Pausar':'Reproducir'
}
function tick(now){
 if(playing){time+=Math.min(.05,(now-last)/1000);draw()}
 last=now;requestAnimationFrame(tick)
}
$('#play').onclick=()=>{playing=!playing;draw()}
$('#reset').onclick=()=>{slider.value=slider.defaultValue;time=0;draw()}
slider.oninput=()=>{time=0;draw()}
for(const button of document.querySelectorAll('.answers button')){
 button.onclick=()=>{
  const result=$('[role=status]'),ok=button.dataset.right==='true'
  for(const item of button.parentElement.children)item.className=''
  button.className=ok?'good':'bad'
  result.textContent=ok?'¡Correcto! '+result.dataset.why:'Inténtalo de nuevo. '+result.dataset.why
 }
}
draw();requestAnimationFrame(tick)
