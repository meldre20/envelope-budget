import {DeleteTransactions} from './DeleteTransactions'
import {Funding} from './Funding'
import {balances,money,cents} from './balances'
import {Import} from './Import'
import {EditPurchase} from './EditPurchase'
import type {Entry,Month} from './api'
import {request, SignIn, useBudget} from './api'
import {useState, useRef} from 'react'
import {createRoot} from 'react-dom/client'
import {Mail,Plus,ArrowRight,ChevronLeft,ChevronRight,House,ShoppingBasket,Car,Utensils,Popcorn,Wallet, X, Search, Pencil} from 'lucide-react'
import {Landscape} from './Landscape'
import './style.css'

const categories = ['Housing','Groceries','Transportation','Dining out','Entertainment']
const colors = ['#217562','#ecaa54','#779de1','#e68273','#a18bd3']
const icons = [House,ShoppingBasket,Car,Utensils,Popcorn]
const now = new Date()
const day = now.getDate()
const initial = {
  funds:420000 as number|null,
  names:categories, limits:[180000,75000,45000,40000,35000],
  entries:[
    {name:'Whole Foods Market',id:1,amount:8642,date:day},
    {name:'Shell',id:2,amount:4820,date:day},
    {name:'Chipotle',id:3,amount:1675,date:Math.max(1,day-1)},
    {name:'Netflix',id:4,amount:2299,date:Math.max(1,day-2)},
    {name:'Trader Joe’s',id:1,amount:9823,date:Math.max(1,day-3)},
    {name:'Car insurance',id:2,amount:15700,date:1},
    {name:'Rent',id:0,amount:145000,date:1}
  ]
}
type Budget = typeof initial
const pages = ['Overview','Envelopes','Transactions']
const demo = typeof location==='undefined' || location.protocol==='file:'
const key = 'envelope-preview-v1'
export function App(){
  const [selected,setSelected]=useState<Set<string>>(new Set())
  const [deleting,setDeleting]=useState<Entry[]|null>(null)
  const [editing,setEditing]=useState<Entry|null>(null)
  const [notice,setNotice]=useState('')
  const [page,setPage]=useState(0)
  const [offset,setOffset]=useState(0)
  const [query,setQuery]=useState('')
  const [expense,setExpense]=useState(true)
  const [books,setBooks]=useState<Record<string,Budget>>(()=>demo ? JSON.parse(localStorage.getItem(key) || '{}') : {})
  const dialog=useRef<HTMLDialogElement>(null)
  const month=new Date(now.getFullYear(),now.getMonth()+offset,1)
  const label=month.toLocaleString('en-US',{month:'long',year:'numeric'})
  const period=month.getFullYear()+'-'+String(month.getMonth()+1).padStart(2,'0')
  const server=useBudget(period,demo)
  const [funding,setFunding]=useState(false)
  const [saving,setSaving]=useState(false)
  if(!demo){
    if(server.state==='locked')return <SignIn reload={server.reload}/>
    if(server.state==='loading')return <main className="signin">Opening your budget…</main>
    if(server.state==='error')return <main className="signin"><p>Could not load your budget.</p><button onClick={server.reload}>Try again</button></main>
  }
  function navigate(next:number){
    setSelected(new Set())
    if(!demo)server.reload()
    setNotice('')
    setOffset(next)
  }
  const budget=demo ? (books[label] ?? (offset===0?initial:{...initial,entries:[]})) : server.budget
  const {names,limits}=budget
  const entries:Entry[]=budget.entries
  const {cash,spent,used,remaining,unassigned}=balances(budget.funds??null,limits,entries)
  const assign=<button className="primary" onClick={()=>setFunding(true)}><Wallet/>{cash===null?'Set balance':'Assign money'}</button>
  async function fund(balance:number,values:number[]){
    if(demo){
      save({...budget,funds:balance+spent,limits:values.map((value,i)=>value+used[i])})
    }else{
      try{
        await request('funding',{month:period,cash:balance,revision:server.revision,
          envelopes:values.map((value,i)=>({id:server.ids[i],spent:used[i],remaining:value}))})
      }catch(e){
        const code=(e as Error).message
        if(code==='401'){setFunding(false);server.lock();return}
        throw Error(code==='409'?'This month changed. Refresh the page before assigning money.':'Could not save. Check your connection and amounts.')
      }
      server.reload()
    }
    setFunding(false)
  }
  function save(next:Budget){
    const updated={...books,[label]:next}
    localStorage.setItem(key,JSON.stringify(updated))
    setBooks(updated)
    dialog.current?.close()
  }
  function targetMonth(value:string){
    const [year,m]=value.split('-').map(Number)
    const offset=(year-now.getFullYear())*12+m-1-now.getMonth()
    const label=new Date(year,m-1,1).toLocaleString('en-US',{month:'long',year:'numeric'})
    return {label,offset,budget:books[label]??(offset===0?initial:{...initial,entries:[]})}
  }
  async function editPurchase(value:string,next:Entry){
    if(!editing)return
    const target=targetMonth(value)
    if(demo){
      const source={...budget,entries:entries.filter(e=>e!==editing)}
      const dest=value===period?source:target.budget
      const updated={...books,[label]:source,[target.label]:{...dest,entries:[next,...dest.entries].sort((a,b)=>b.date-a.date)}}
      localStorage.setItem(key,JSON.stringify(updated))
      setBooks(updated)
    }else{
      const path=editing.import_id!=null?'history/'+editing.import_id:'expenses/'+editing.expense_id
      await request(path,{...next,month:value,revision:editing.revision})
    }
    setEditing(null)
    setQuery('')
    navigate(target.offset)
    setNotice('Transaction updated in '+target.label+'.')
  }
  function go(p:number){setSelected(new Set());setNotice('');setPage(p);setQuery('');window.scrollTo(0,0)}
  function open(isExpense:boolean){
    setSelected(new Set())
    setExpense(isExpense)
    dialog.current?.showModal()
  }
  function badge(i:number){
    if(i<0)return <span className="badge"><Wallet size={19}/></span>
    const Icon=icons[i]??Wallet
    const color=colors[i%5]
    return <span className="badge" style={{background:color+'1c',color}}><Icon size={19}/></span>
  }
  const filtered=entries.filter(e=>[e.name,names[e.id],e.envelope,e.account,e.notes,e.kind].join(' ').toLowerCase().includes(query.toLowerCase()))
  function selectionKey(entry:Entry,index:number){
    if(demo)return 'demo-'+index
    return [entry.expense_id,entry.import_id,entry.revision].join(':')
  }
  const chosen=filtered.filter((entry,i)=>selected.has(selectionKey(entry,i)))
  async function remove(rows:Entry[]){
    if(demo){
      const removed=new Set(rows)
      save({...budget,entries:entries.filter(entry=>!removed.has(entry))})
    }else{
      const items=rows.map(e=>({source:e.import_id!=null?'imported':'manual',id:e.import_id??e.expense_id,revision:e.revision}))
      try{await request('transactions/delete',{month:period,items})}
      catch(e){
        if((e as Error).message!=='401')throw e
        setDeleting(null);setEditing(null);setSelected(new Set());server.lock();return
      }
      server.reload()
    }
    setNotice('Deleted '+rows.length+(rows.length===1?' transaction.':' transactions.'))
    setDeleting(null);setEditing(null)
    setSelected(new Set())
  }
  const action=(isExpense:boolean)=><button className="primary" onClick={()=>open(isExpense)}><Plus size={17}/>Add {isExpense?'transaction':'envelope'}</button>
  return <>
    <header><div className="wrap bar">
      <strong><span><Mail size={23}/></span>Envelope</strong>
      <nav>{pages.map((name,i)=><button key={name} className={page===i?'active':''} onClick={()=>go(i)}>{name}</button>)}</nav>
      {demo?<small>Demo data</small>:<button className="logout" onClick={async()=>{
        try {await request('logout',{});setSelected(new Set());setQuery('');setPage(0);server.lock()}
        catch {alert('Sign out failed. Please retry.')}
      }}>Sign out</button>}
    </div></header>
    <main className="wrap">
      <section className="heading"><h1>{pages[page]}</h1>
        <div className="month"><button aria-label="Previous month" onClick={()=>navigate(offset-1)}><ChevronLeft/></button>{label}<button aria-label="Next month" onClick={()=>navigate(offset+1)}><ChevronRight/></button></div>
        {action(page!==1 && names.length>0)}
      </section>
      {page===1&&<article className="fundBar">
        <div>Money I have<b>{cash===null?'Not set':money(cash)}</b></div>
        <div>Left to assign<b className={(unassigned??0)<0?'negative':''}>{unassigned===null?'—':money(unassigned)}</b></div>
        {assign}
      </article>}
      {page!==2&&unassigned!==null&&unassigned<0&&<p role="alert">Your envelopes exceed your remaining cash by {money(-unassigned)}. Adjust your assignments.</p>}
      {notice&&<p role="status">{notice}</p>}
      <div className={page?'':'grid'}>
        {!page&&<>
          <article className="hero"><Landscape/><div className="balance">Money I have<b>{cash===null?'Not set':money(cash)}</b></div>
          {assign}
          <div className="numbers"><div>Left to assign<b className={(unassigned??0)<0?'negative':''}>{unassigned===null?'—':money(unassigned)}</b></div><div>Spent<b>{money(spent)}</b></div></div></article>
          <article><h2>Spending by envelope</h2>
            <div className="breakdown">
              <svg viewBox="0 0 120 120" role="img" aria-label={money(spent)+' spent'}>
                <circle cx="60" cy="60" r="51" fill="none" stroke="#eef1ed" strokeWidth="14"/>
                {spent>0&&used.map((v,i)=><circle key={i} cx="60" cy="60" r="51" fill="none" stroke={colors[i%5]} strokeWidth="14" pathLength="100" strokeDasharray={Math.max(0,100*v/spent-.35)+' 100'} strokeDashoffset={-100*used.slice(0,i).reduce((a,b)=>a+b,0)/spent} transform="rotate(-90 60 60)"/>)}
                <text x="60" y="60" textAnchor="middle" fontSize="19" fontWeight="bold">{budget.funds?Math.round(100*spent/budget.funds)+'%':'—'}</text>
                <text x="60" y="74" textAnchor="middle" fontSize="9" fill="#63766e">of funds</text>
              </svg>
              <div className="legend">{names.map((n,i)=><div key={i}><i style={{background:colors[i%5]}}/>{n}<b>{money(used[i])}</b></div>)}</div>
            </div>
          </article>
        </>}
        {page!==2&&<article><h2>Envelopes{!page&&<button onClick={()=>go(1)}>View all <ArrowRight/></button>}</h2>
          {!names.length&&<p>Add your first envelope to set a budget for {label}.</p>}<div className="row labels"><span>Envelope</span><span>Spent / Assigned</span><span>Available</span></div>
          {names.slice(0,page?undefined:5).map((n,i)=><div className="row" key={i}>
            <div>{badge(i)}{n}</div><div className="progress">{money(used[i])} / {money(limits[i])}<div><div style={{width:(limits[i]?Math.min(100,100*used[i]/limits[i]):used[i]?100:0)+'%',background:colors[i%5]}}/></div></div>
            <b style={{color:used[i]>limits[i]?'#b24036':undefined}}>{money(remaining[i])}</b>
          </div>)}
        </article>}
        {page!==1&&<article><h2>{page?'Transactions':'Recent transactions'}{!page&&<button onClick={()=>go(2)}>View all <ArrowRight/></button>}</h2>
          {page===2&&!demo&&<>
            <div className="historyTools">
              <Import lock={server.lock} done={(month,message)=>{
                const [year,m]=month.split('-').map(Number)
                navigate((year-now.getFullYear())*12+m-1-now.getMonth())
                setQuery('');setNotice(message)
              }}/>
              <input aria-label="Jump to month" type="month" value={period} onChange={e=>{
                const [year,m]=e.target.value.split('-').map(Number)
                if(year&&m)navigate((year-now.getFullYear())*12+m-1-now.getMonth())
              }}/>
            </div>

          </>}
          {page===2&&<label className="search"><Search size={18}/><input placeholder="Search merchant or envelope" value={query} onChange={e=>{setSelected(new Set());setQuery(e.target.value)}}/></label>}
          {page===2&&filtered.length>0&&<div className="selectionBar">
            <label className="checkLabel"><input type="checkbox" checked={chosen.length===filtered.length}
              ref={el=>{if(el)el.indeterminate=chosen.length>0&&chosen.length<filtered.length}}
              onChange={e=>setSelected(new Set(e.target.checked?filtered.map(selectionKey):[]))}/>
              Select all {filtered.length}{query?' matches':''}</label>
            <button className="danger" disabled={!chosen.length} onClick={()=>setDeleting(chosen)}>Delete selected ({chosen.length})</button>
          </div>}
          {filtered.slice(0,page?undefined:5).map((e,i)=><div className="tx" key={i}>
            {page===2&&<input type="checkbox" aria-label={'Select '+e.name+' on '+label.slice(0,3)+' '+e.date} checked={selected.has(selectionKey(e,i))} onChange={event=>{
              const next=new Set(selected)
              const key=selectionKey(e,i)
              if(event.target.checked)next.add(key)
              else next.delete(key)
              setSelected(next)
            }}/>}
            {badge(e.id)}<div>{e.name}<small>{[names[e.id]||e.envelope,e.account,e.kind,e.id<0?'History only':'',label.slice(0,3)+' '+e.date].filter(Boolean).join(' · ')}</small>{page===2&&e.notes&&<small>{e.notes}</small>}{page===2&&e.details&&<small>{e.details.split('||').join(' · ').replaceAll('|',' $')}</small>}</div><b>{e.amount>0?'−':e.amount<0?'+':''}{money(Math.abs(e.amount))}</b>
            <button className="editPurchase" aria-label={'Edit '+e.name+' on '+label.slice(0,3)+' '+e.date} title="Edit transaction" onClick={()=>{setSelected(new Set());setEditing(e)}}><Pencil/></button>
          </div>)}
          {!filtered.length&&<p>{query?'No matching transactions.':'No transactions this month.'}</p>}
        </article>}
      </div>
    </main>
    {deleting&&<DeleteTransactions rows={deleting} month={label} cancel={()=>setDeleting(null)} remove={()=>remove(deleting)}/>}
    {editing&&<EditPurchase entry={editing} period={period}
      initial={names.map((name,i)=>({name,id:demo?i:server.ids[i]}))}
      load={async value=>{
        if(demo)return targetMonth(value).budget.names.map((name,id)=>({name,id}))
        const target:Month=await (await request('budget/'+value)).json()
        return target.envelopes
      }}
      save={editPurchase} onDelete={()=>setDeleting([editing])} close={()=>setEditing(null)} lock={()=>{setEditing(null);server.lock()}}/>}
    {funding&&<Funding month={label} cash={cash} names={names} remaining={remaining} used={used} close={()=>setFunding(false)} save={fund}/>}
    <dialog ref={dialog}><form key={String(expense)} onSubmit={async event=>{
      event.preventDefault()
      const data=new FormData(event.currentTarget)
      const name=String(data.get('name')).trim()
      const amount=expense?cents(String(data.get('amount'))):0
      if(!expense&&names.some(n=>n.toLowerCase()===name.toLowerCase()))return alert('This envelope already exists.')
      if(!demo){
        if(saving)return
        setSaving(true)
        const payload={month:period,name,amount}
        try {
          if(expense)await request('expenses',{...payload,id:server.ids[Number(data.get('id'))],date:Number(data.get('day'))})
          else await request('envelopes',payload)
          dialog.current?.close()
          server.reload()
        }catch(e){
          const code=(e as Error).message
          if(code==='401')server.lock()
          else alert(code==='409'?'This envelope already exists.':'Could not confirm the save. Check your budget before retrying.')
        }finally{setSaving(false)}
        return
      }
      if(expense)save({...budget,entries:[{name,amount,id:Number(data.get('id')),date:Number(data.get('day'))},...entries].sort((a,b)=>b.date-a.date)})
      else save({...budget,names:[...names,name],limits:[...limits,amount]})
      event.currentTarget.reset()
    }}>
      <h2>Add {expense?'transaction':'envelope'}<button type="button" aria-label="Close" onClick={()=>dialog.current?.close()}><X/></button></h2>
      <p>{label}{demo?' · Saved in this browser only':''}</p>
      {!expense&&<p>New envelopes start empty. Use Assign money to fill them from your balance.</p>}
      <label>{expense?'Merchant':'Envelope name'}<input name="name" required pattern=".*\S.*" maxLength={expense?45:256}/></label>
      {expense&&<label>Expense ($)<input name="amount" type="number" min=".01" max="99999999" step=".01" required/></label>}
      {expense&&<><label>Envelope<select name="id">{names.map((n,i)=><option key={i} value={i}>{n}</option>)}</select></label>
      <label>Day of month<input type="number" name="day" min="1" max={new Date(month.getFullYear(),month.getMonth()+1,0).getDate()} defaultValue={offset?1:day} required/></label></>}
      <button disabled={saving} className="primary">Save {expense?'transaction':'envelope'}</button>
    </form></dialog>
  </>
}
if(typeof document !== "undefined") createRoot(document.getElementById('root')!).render(<App/>)
