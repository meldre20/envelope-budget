import {setupStep} from './setup'
import {ManageEnvelope} from './ManageEnvelope'
import {SpendingChart,color} from './SpendingChart'
import {DeleteTransactions} from './DeleteTransactions'
import {Funding} from './Funding'
import {balances,balanceTotals,money,cents} from './balances'
import {Import} from './Import'
import {EditPurchase} from './EditPurchase'
import type {Entry} from './api'
import {request, SignIn, useBudget} from './api'
import {useState, useRef} from 'react'
import {createRoot} from 'react-dom/client'
import {Mail,Plus,ArrowRight,ChevronLeft,ChevronRight,House,ShoppingBasket,Car,Utensils,Popcorn,Wallet, X, Search, Pencil} from 'lucide-react'
import {Landscape} from './Landscape'
import './style.css'

const categories = ['Housing','Groceries','Transportation','Dining out','Entertainment']
const icons = [House,ShoppingBasket,Car,Utensils,Popcorn]
const now = new Date()
const day = now.getDate()
const targetDate=[now.getFullYear(),String(now.getMonth()+1).padStart(2,'0'),String(day).padStart(2,'0')].join('-')
const currentLabel=now.toLocaleString('en-US',{month:'long',year:'numeric'})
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
  const [managing,setManaging]=useState<number|null>(null)
  const [logoutError,setLogoutError]=useState(false)
  const [createError,setCreateError]=useState('')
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
    if(!demo&&next===offset)server.reload()
    setNotice('')
    setOffset(next)
  }
  const home=books[currentLabel]??initial
  const budget=demo ? {...home,entries:books[label]?.entries??(offset===0?initial.entries:[])} : server.budget
  const {names,limits}=budget
  const entries:Entry[]=budget.entries
  const monthly=balances(null,limits,entries).used
  const demoEntries=demo?Object.values({[currentLabel]:initial,...books}).flatMap(b=>b.entries):[]
  const lifetime=demo?balances(null,limits,demoEntries).used:server.lifetime
  const used=demo?lifetime:server.used
  const {cash,spent,remaining,assigned,unassigned}=balanceTotals(budget.funds??null,limits,used)
  const assign=<button className="primary" onClick={()=>setFunding(true)}><Wallet/>{cash===null?'Set balance':'Assign money'}</button>
  async function fund(balance:number,values:number[]){
    if(demo){
      save({...budget,funds:balance+spent,limits:values.map((value,i)=>value+used[i])})
    }else{
      try{
        await request('funding',{cash:balance,revision:server.revision,
          envelopes:values.map((value,i)=>({id:server.ids[i],spent:used[i],remaining:value}))})
      }catch(e){
        const code=(e as Error).message
        if(code==='401'){setFunding(false);server.lock();return}
        throw Error(code==='409'?'Your balances changed. Refresh the page before assigning money.':'Could not save. Check your connection and amounts.')
      }
      server.reload()
    }
    setFunding(false)
    setNotice('Balance and assignments saved.')
  }
  function save(next:Budget){
    const updated={...books,[currentLabel]:{...home,names:next.names,limits:next.limits,funds:next.funds}}
    updated[label]={...next}
    localStorage.setItem(key,JSON.stringify(updated))
    setBooks(updated)
    dialog.current?.close()
  }
  function targetMonth(value:string){
    const [year,m]=value.split('-').map(Number)
    const offset=(year-now.getFullYear())*12+m-1-now.getMonth()
    const label=new Date(year,m-1,1).toLocaleString('en-US',{month:'long',year:'numeric'})
    return {label,offset,budget:{...home,entries:books[label]?.entries??(offset===0?initial.entries:[])}}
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
  async function manageEnvelope(index:number,next:string|null){
    const current=names[index]
    if(next!==null&&names.some((n,i)=>i!==index&&n.toLowerCase()===next.toLowerCase()))throw Error('409')
    if(demo){
      const updatedNames=names.slice()
      const updatedLimits=limits.slice()
      if(next===null){
        if(demoEntries.some(e=>e.id===index))throw Error('409')
        if(limits[index])throw Error('422')
        updatedNames.splice(index,1)
        updatedLimits.splice(index,1)
      }else updatedNames[index]=next
      const updated=Object.fromEntries(Object.entries({[currentLabel]:initial,...books}).map(([month,book])=>[
        month,{...book,names:updatedNames,limits:updatedLimits,entries:book.entries.map(e=>
          next===null&&e.id>index?{...e,id:e.id-1}:e)}
      ]))
      localStorage.setItem(key,JSON.stringify(updated))
      setBooks(updated)
    }else{
      const path='envelopes/'+server.ids[index]+(next===null?'/delete':'/rename')
      try{await request(path,{current,name:next})}
      catch(e){
        if((e as Error).message!=='401')throw e
        setManaging(null);server.lock();return
      }
      server.reload()
    }
    setManaging(null)
    setNotice(next===null?'Deleted “'+current+'”.':'Renamed “'+current+'” to “'+next+'”.')
  }
  function go(p:number){setSelected(new Set());setNotice('');setPage(p);setQuery('');window.scrollTo(0,0)}
  function open(isExpense:boolean){
    setSelected(new Set())
    setCreateError('')
    setExpense(isExpense)
    dialog.current?.querySelector('form')?.reset()
    dialog.current?.showModal()
  }
  function badge(i:number){
    if(i<0)return <span className="badge"><Wallet size={19}/></span>
    const Icon=icons[i]??Wallet
    const shade=color(i)
    return <span className="badge" style={{background:'color-mix(in srgb, '+shade+' 12%, white)',color:shade}}><Icon size={19}/></span>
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
  const step=setupStep(cash,limits,lifetime)
  const guide=step&&{
    balance:['Set your starting balance','Enter the money you have available today, including anything already set aside.','Set balance'],
    envelope:['Create your first envelope','Choose a spending category, like Groceries. You can add more at any time.','Add envelope'],
    assign:['Set money aside',`You have ${money(cash??0)} available. Choose how much to put in each envelope. You can leave some unassigned.`,'Assign money'],
    purchase:['Record your first purchase','When you buy something, enter the merchant, amount and date. Pick the envelope to spend from.','Add transaction']
  }[step]
  const monthPicker=<div className="periodControls">
    <button className="thisMonth" disabled={!offset} onClick={()=>navigate(0)}>This month</button>
    <div className="month"><button aria-label="Previous month" onClick={()=>navigate(offset-1)}><ChevronLeft/></button><span aria-live="polite">{label}</span><button aria-label="Next month" onClick={()=>navigate(offset+1)}><ChevronRight/></button></div>
  </div>
  const action=(isExpense:boolean)=><button className="primary" onClick={()=>open(isExpense)}><Plus size={17}/>Add {isExpense?'transaction':'envelope'}</button>
  return <>
    <header><div className="wrap bar">
      <strong><span><Mail size={23}/></span>Envelope</strong>
      <nav>{pages.map((name,i)=><button key={name} className={page===i?'active':''} onClick={()=>go(i)}>{name}</button>)}</nav>
      {demo?<small>Demo data</small>:<button className="logout" onClick={async()=>{
        setLogoutError(false)
        try {await request('logout',{});setSelected(new Set());setQuery('');setPage(0);server.lock()}
        catch {setLogoutError(true)}
      }}>Sign out</button>}
    </div></header>
    <main className="wrap">
      {logoutError&&<p role="alert">Sign out failed. Please retry.</p>}
      <section className="heading"><h1>{pages[page]}</h1>
        {page===2&&monthPicker}
        {(page!==0||!guide)&&action(page!==1 && names.length>0)}
      </section>
      {page===0&&guide&&<section className="setup" aria-labelledby="setup-title">
        <div>
          <h2 id="setup-title">{guide[0]}</h2>
          <p>{guide[1]}</p>
        </div>
        <button className="primary" onClick={()=>{
          if(step==='balance'||step==='assign')setFunding(true)
          else open(step==='purchase')
        }}>{guide[2]}<ArrowRight aria-hidden="true"/></button>
      </section>}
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
          {step!=='balance'&&step!=='assign'&&assign}
          <div className="numbers"><div>Left to assign<b className={(unassigned??0)<0?'negative':''}>{unassigned===null?'—':money(unassigned)}</b></div><div>In envelopes<b>{money(assigned)}</b></div></div></article>
        </>}
        {page!==2&&<article className="liveEnvelopes"><h2>Envelope balances{!page&&<button onClick={()=>go(1)}>View all <ArrowRight/></button>}</h2>
          {!names.length&&<p>Envelopes show how much you have left for each category. Your balances carry over each month.</p>}
          {!page&&(step==='balance'||step==='assign')&&<button className="setupLink" onClick={()=>open(names.length>0)}>
            <Plus/>Add {names.length?'transaction':'envelope'}
          </button>}
          <div className={page?'':'shortList'}>{names.map((n,i)=><div className="liveRow" key={i}>
            {badge(i)}<span>{n}</span><b className={remaining[i]<0?'negative':''}>{money(remaining[i])}</b>
            {page===1&&<button className="manageButton" aria-label={'Manage '+n} onClick={()=>setManaging(i)}><Pencil/>Manage</button>}
          </div>)}</div>
        </article>}
        {!page&&<>
          <section className="historyHeader"><h2>Spending history</h2>{monthPicker}</section>
          <SpendingChart names={names} monthly={monthly} lifetime={lifetime} label={label} loading={server.changingMonth}/>
        </>}
        {page!==1&&<article><h2>{page?'Transactions':label+' transactions'}{!page&&<button onClick={()=>go(2)}>View all <ArrowRight/></button>}</h2>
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
          {page===2&&<label className="search"><Search size={18}/><input type="search" aria-label="Search merchant or envelope" placeholder="Search merchant or envelope" value={query} onChange={e=>{setSelected(new Set());setQuery(e.target.value)}}/></label>}
          {page===2&&filtered.length>0&&<div className="selectionBar">
            <label className="checkLabel"><input type="checkbox" checked={chosen.length===filtered.length}
              ref={el=>{if(el)el.indeterminate=chosen.length>0&&chosen.length<filtered.length}}
              onChange={e=>setSelected(new Set(e.target.checked?filtered.map(selectionKey):[]))}/>
              Select all {filtered.length}{query?' matches':''}</label>
            <button className="danger" disabled={!chosen.length} onClick={()=>setDeleting(chosen)}>Delete selected ({chosen.length})</button>
          </div>}
          {filtered.slice(0,page?undefined:5).map((e,i)=><div className="tx" key={i}>
            {page===2&&<label className="selectRow"><input type="checkbox" aria-label={'Select '+e.name+' on '+label.slice(0,3)+' '+e.date} checked={selected.has(selectionKey(e,i))} onChange={event=>{
              const next=new Set(selected)
              const key=selectionKey(e,i)
              if(event.target.checked)next.add(key)
              else next.delete(key)
              setSelected(next)
            }}/></label>}
            {badge(e.id)}<div>{e.name}<small>{[names[e.id]||e.envelope,e.account,e.kind,e.id<0?'History only':'',label.slice(0,3)+' '+e.date].filter(Boolean).join(' · ')}</small>{page===2&&e.notes&&<small>{e.notes}</small>}{page===2&&e.details&&<small>{e.details.split('||').join(' · ').replaceAll('|',' $')}</small>}</div><b>{e.amount>0?'−':e.amount<0?'+':''}{money(Math.abs(e.amount))}</b>
            <button className="editPurchase" aria-label={'Edit '+e.name+' on '+label.slice(0,3)+' '+e.date} title="Edit transaction" onClick={()=>{setSelected(new Set());setEditing(e)}}><Pencil/></button>
          </div>)}
          {!filtered.length&&<p>{server.changingMonth?'Loading transactions…':query?'No matching transactions.':'No transactions this month.'}</p>}
        </article>}
      </div>
    </main>
    {deleting&&<DeleteTransactions rows={deleting} month={label} cancel={()=>setDeleting(null)} remove={()=>remove(deleting)}/>}
    {editing&&<EditPurchase entry={editing} period={period}
      initial={names.map((name,i)=>({name,id:demo?i:server.ids[i]}))}
      save={editPurchase} onDelete={()=>setDeleting([editing])} close={()=>setEditing(null)} lock={()=>{setEditing(null);server.lock()}}/>}
    {managing!==null&&<ManageEnvelope current={names[managing]}
      assigned={demo?limits[managing]>0:server.envelopes[managing].assigned}
      history={demo?demoEntries.some(entry=>entry.id===managing):server.envelopes[managing].history}
      close={()=>setManaging(null)} submit={name=>manageEnvelope(managing,name)}/>}
    {funding&&<Funding cash={cash} names={names} remaining={remaining} used={used} close={()=>setFunding(false)} save={fund}/>}
    <dialog ref={dialog} aria-labelledby="create-title" onCancel={e=>{if(saving)e.preventDefault()}}><form key={String(expense)+period+page} onInput={()=>setCreateError('')} onSubmit={async event=>{
      event.preventDefault()
      const data=new FormData(event.currentTarget)
      const name=String(data.get('name')).trim()
      const date=String(data.get('posted')??'')
      const destination=expense?targetMonth(date.slice(0,7)):null
      const amount=expense?cents(String(data.get('amount'))):0
      if(expense&&(!Number.isSafeInteger(amount)||amount<=0))return setCreateError('Enter a positive amount with up to two decimal places.')
      if(!expense&&names.some(n=>n.toLowerCase()===name.toLowerCase()))return setCreateError('This envelope already exists.')
      if(!demo){
        if(saving)return
        setCreateError('')
        setSaving(true)
        const payload={month:expense?date.slice(0,7):period,name,amount}
        try {
          if(expense)await request('expenses',{...payload,id:server.ids[Number(data.get('id'))],date:Number(date.slice(8))})
          else await request('envelopes',payload)
          dialog.current?.close()
          if(destination){
            setQuery('')
            navigate(destination.offset)
            setNotice('Transaction saved in '+destination.label+'.')
          }else{
            server.reload()
            setNotice('Envelope created.')
          }
        }catch(e){
          const code=(e as Error).message
          if(code==='401')server.lock()
          else setCreateError(code==='409'?'That name is in use or reserved for earlier imports.':'Could not confirm the save. Check your budget before retrying.')
        }finally{setSaving(false)}
        return
      }
      if(destination){
        const next={name,amount,id:Number(data.get('id')),date:Number(date.slice(8))}
        const updated={...books,[destination.label]:{...destination.budget,entries:[next,...destination.budget.entries].sort((a,b)=>b.date-a.date)}}
        localStorage.setItem(key,JSON.stringify(updated))
        setBooks(updated)
        dialog.current?.close()
        setQuery('')
        navigate(destination.offset)
        setNotice('Transaction saved in '+destination.label+'.')
      }
      else save({...budget,names:[...names,name],limits:[...limits,amount]})
      event.currentTarget.reset()
    }}>
      <h2 id="create-title">Add {expense?'transaction':'envelope'}<button type="button" aria-label="Close" disabled={saving} onClick={()=>dialog.current?.close()}><X/></button></h2>
      <p>{expense?'This purchase reduces your cash and the selected envelope balance.':'Shared across all months'}{demo?' · Saved in this browser only':''}</p>
      {!expense&&<p>New envelopes start empty. Use Assign money to fill them from your balance.</p>}
      <label>{expense?'Merchant':'Envelope name'}<input name="name" placeholder={expense?'e.g. Corner Market':'e.g. Groceries'} required pattern=".*\S.*" maxLength={expense?45:256}/></label>
      {expense&&<label>Expense ($)<input name="amount" type="number" inputMode="decimal" min=".01" max="99999999" step=".01" required/></label>}
      {expense&&<><label>Envelope<select name="id">{names.map((n,i)=><option key={i} value={i}>{n}</option>)}</select></label>
      <label>Date<input type="date" name="posted" min="1000-01-01" max="9999-12-31" defaultValue={page===2&&offset?period+'-01':targetDate} required/></label></>}
      {createError&&<p role="alert">{createError}</p>}
      <button disabled={saving} className="primary">Save {expense?'transaction':'envelope'}</button>
    </form></dialog>
  </>
}
if(typeof document !== "undefined") createRoot(document.getElementById('root')!).render(<App/>)
