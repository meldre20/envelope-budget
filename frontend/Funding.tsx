import {useEffect,useRef,useState} from 'react'
import {X} from 'lucide-react'
import {money,cents} from './balances'

type Props={
  cash:number|null
  names:string[]
  used:number[]
  remaining:number[]
  close:()=>void
  save:(cash:number,values:number[])=>Promise<void>
}

const dollars=(value:number)=>(value/100).toFixed(2)

export function Funding({cash,names,used,remaining,close,save}:Props){
  const dialog=useRef<HTMLDialogElement>(null)
  const [balance,setBalance]=useState(cash===null?'':dollars(cash))
  const [values,setValues]=useState(()=>remaining.map(dollars))
  const [pending,setPending]=useState(false)
  const [error,setError]=useState('')
  useEffect(()=>{dialog.current?.showModal()},[])
  const amounts=values.map(v=>v.startsWith('-')?-cents(v.slice(1)):cents(v||'0'))
  const assigned=amounts.reduce((a,b)=>a+b,0)
  const left=cents(balance)-assigned
  function update(index:number,value:string){
    setValues(values.map((v,i)=>i===index?value:v))
  }
  return <dialog className="funding" aria-labelledby="fund-title" ref={dialog} onCancel={e=>{if(pending)e.preventDefault()}} onClose={close}>
    <form onSubmit={async event=>{
      event.preventDefault()
      if(pending||!Number.isFinite(left)||left<0)return
      setError('')
      setPending(true)
      try{await save(cents(balance),amounts)}
      catch(e){setError((e as Error).message);setPending(false)}
    }}>
      <h2 id="fund-title">{cash===null?'Set balance':'Assign money'}<button disabled={pending} type="button" onClick={close} aria-label="Close"><X/></button></h2>
      <p>Enter what you have now, after expenses already recorded. Include money already in your envelopes.</p>
      <label>Money I have ($)
        <input autoFocus required type="number" inputMode="decimal" min="0" max="99999999" step=".01" placeholder="0.00" value={balance} onChange={e=>setBalance(e.target.value)}/>
      </label>
      <div className="fundTotals">
        <div>In envelopes<b>{Number.isFinite(assigned)?money(assigned):'—'}</b></div>
        <div>{left<0?'Overassigned':'Left to assign'}<b className={left<0?'negative':''}>{Number.isFinite(left)?money(Math.abs(left)):'—'}</b></div>
      </div>
      {names.length?<p>Set how much should be left in each envelope today. Past spending stays recorded.</p>:<p>Save your balance, then add envelopes to start assigning money.</p>}
      {remaining.some(n=>n<0)&&<p>Negative balances count toward your envelope total. Raise one to zero to cover the shortfall.</p>}
      <div className="fundRows">
        {names.map((name,i)=><label key={i}>
          <span>{name}<small>{money(used[i])} spent since setup</small></span>
          <input type="number" inputMode="decimal" aria-label={name+' remaining dollars'} min={Math.min(0,remaining[i])/100} step=".01" max="99999999" placeholder="0.00" value={values[i]} onFocus={e=>e.target.select()} onChange={e=>update(i,e.target.value)}/>
        </label>)}
      </div>
      {balance!==''&&!Number.isFinite(left)&&<p role="alert">Enter dollar amounts with up to two decimal places.</p>}
      {left<0&&<p role="alert">Reduce your assignments by {money(-left)} to match your balance.</p>}
      {error&&<p role="alert">{error}</p>}
      <button className="primary" disabled={pending||!Number.isFinite(left)||left<0}>{pending?'Saving…':names.length?'Save balance and assignments':'Save balance'}</button>
    </form>
  </dialog>
}
