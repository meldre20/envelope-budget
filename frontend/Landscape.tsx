export function Landscape(){
  function forest(start:number, count:number, base:number, size:number, color:string){
    return Array.from({length:count},(_,i)=>{
      const x=start+i*7
      const y=base+Math.sin(x/45)*8
      const h=size*(.36+.64*Math.abs(Math.sin(i*78.3)))
      return <use key={i} href="#fir" transform={`translate(${x} ${y}) scale(${h/100})`} fill={color}/>
    })
  }
  return <svg aria-hidden="true" className="scene" viewBox="0 0 660 260" preserveAspectRatio="none">
    <defs>
      <path id="fir" d="M0 -100L-10 -68L-5 -70L-16 -46L-9 -49L-21 -22L-14 -26L-26 -4L-2 -6V2H2V-6L26 -4L14 -26L21 -22L9 -49L16 -46L5 -70L10 -68Z"/>
      <linearGradient id="mist"><stop stopColor="#deefe6"/><stop offset="1" stopColor="#deefe6" stopOpacity="0"/></linearGradient>
    </defs>
    <circle cx="505" cy="77" r="39" fill="#fff4cc"/>
    <path fill="#accfc1" d="M170 168L307 116L340 123L415 81L448 101L469 97L522 127L603 72L660 99V210H170Z"/>
    <path fill="#86b7a9" d="M220 188L372 135L407 144L472 117L502 132L584 101L660 54V210H220Z"/>
    <path fill="#57978a" d="M238 183Q330 127 413 167L460 178Q543 158 660 93V214H238Z"/>
    <path fill="#b4dace" d="M200 178H660V260H200Z"/>
    <path stroke="#e7f6df" strokeWidth="2" d="M460 186h64m-84 7h43m-10 10h68m-127 8h45m20 12h42m-130 6h50"/>
    {forest(512,24,184,45,'#357969')}
    <path fill="#357969" d="M482 191L660 165V200Z"/>
    {forest(270,21,218,49,'#498c79')}
    <path fill="#498c79" d="M220 198Q339 191 462 225L220 242Z"/>
    {forest(545,19,241,94,'#205c50')}
    <path fill="#205c50" d="M346 260Q553 242 660 210V260Z"/>
    {forest(612,9,247,136,'#134b42')}
    <path fill="#134b42" d="M457 260L660 232V260Z"/>
    <path d="M392 54q6 -2 10 4q2 -6 9 -7m-42 16q5 -1 8 3q2 -5 7 -5m47 -26q5 0 7 4q3 -5 8 -5" fill="none" stroke="#427367" strokeWidth="1.6"/>
    <rect width="420" height="260" fill="url(#mist)"/>
  </svg>
}
