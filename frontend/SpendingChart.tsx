import {useState} from 'react'
import {money} from './balances'

const palette=['#217562','#ecaa54','#779de1','#e68273','#a18bd3','#329da0','#b86791','#879d45','#48699b','#c57439']
export const color=(i:number)=>palette[i]??`hsl(${(i*137.508)%360} 48% 46%)`

type Props={loading:boolean,names:string[],monthly:number[],lifetime:number[],label:string}
export function SpendingChart({loading,names,monthly,lifetime,label}:Props){
  const [all,setAll]=useState(false)
  const [active,setActive]=useState<number|null>(null)
  const amounts=all?lifetime:monthly
  const total=amounts.reduce((sum,n)=>sum+n,0)
  const segments=amounts.map((value,i)=>({value,i})).filter(s=>s.value>0).sort((a,b)=>b.value-a.value)
  const current=active!==null&&amounts[active]>0?active:null
  const percent=(i:number)=>(100*amounts[i]/total).toLocaleString('en-US',{maximumFractionDigits:1})+'%'
  const describe=(i:number)=>names[i]+', '+money(amounts[i])+', '+percent(i)
  let offset=0
  return <article className="chart">
    <h2>Spending by envelope</h2>
    <div className="chartTabs" role="group" aria-label="Spending period">
      {[label,'All time'].map((text,index)=><button key={text} aria-pressed={all===(index===1)}
        onClick={()=>{setActive(null);setAll(index===1)}}>{text}</button>)}
    </div>
    {loading&&!all?<p>Loading spending…</p>:!total?<p>No spending recorded {all?'yet':'in '+label}.</p>:
    <div className="chartBody">
      <div className="ring">
        <svg viewBox="0 0 124 124" aria-label={'Spending for '+(all?'all time':label)}>
          {segments.map(({value,i})=>{
            const length=100*value/total
            const start=offset
            offset+=length
            return <circle key={i} cx="62" cy="62" r="49" fill="none" pathLength="100"
              transform="rotate(-90 62 62)" stroke={color(i)} strokeWidth={current===i?23:18}
              strokeDasharray={length+' 100'} strokeDashoffset={-start}
              opacity={current===null||current===i?1:.48} tabIndex={0} role="button" aria-label={describe(i)}
              onMouseEnter={()=>setActive(i)} onMouseLeave={()=>setActive(null)}
              onFocus={()=>setActive(i)} onBlur={()=>setActive(null)} onClick={()=>setActive(i)}
              onKeyDown={e=>{if(e.key==='Escape')setActive(null);if(e.key==='Enter'||e.key===' '){e.preventDefault();setActive(i)}}}/>
          })}
        </svg>
        <div className="ringLabel" aria-live="polite">
          <small>{current===null?'Total spent':names[current]}</small>
          <b>{money(current===null?total:amounts[current])}</b>
          {current!==null&&<small>{percent(current)}</small>}
        </div>
      </div>
      <div className="chartList">{segments.map(({value,i})=>
        <button key={i} className={current===i?'highlight':''} aria-label={describe(i)}
          onMouseEnter={()=>setActive(i)} onMouseLeave={()=>setActive(null)} onFocus={()=>setActive(i)}
          onBlur={()=>setActive(null)} onClick={()=>setActive(i)}>
          <i style={{background:color(i)}}/>{names[i]}<b>{money(value)}</b>
        </button>)}</div>
    </div>}
  </article>
}
