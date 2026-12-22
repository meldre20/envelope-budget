import {useState, useRef} from 'react'
import {createRoot} from 'react-dom/client'
import {Mail,Plus,ArrowRight,ChevronLeft,ChevronRight,House,ShoppingBasket,Car,Utensils,Popcorn,Wallet, X, Search} from 'lucide-react'
import {Landscape} from './Landscape'
import './style.css'

const categories = ['Housing','Groceries','Transportation','Dining out','Entertainment']
const colors = ['#217562','#ecaa54','#779de1','#e68273','#a18bd3']
const icons = [House,ShoppingBasket,Car,Utensils,Popcorn]
const now = new Date()
const day = now.getDate()
const initial = {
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
const usd = new Intl.NumberFormat('en-US',{style:'currency',currency:'USD'})
const money = (n:number)=>usd.format(n/100)
const sum = (values:number[])=>values.reduce((a,b)=>a+b,0)
const pages = ['Overview','Envelopes','Transactions']
const key = 'envelope-preview-v1'
export function App(){
  const [page,setPage]=useState(0)
  const [offset,setOffset]=useState(0)
  const [query,setQuery]=useState('')
  const [expense,setExpense]=useState(true)
  const [books,setBooks]=useState<Record<string,Budget>>(()=>JSON.parse(localStorage.getItem(key) || '{}'))
  const dialog=useRef<HTMLDialogElement>(null)
  const month=new Date(now.getFullYear(),now.getMonth()+offset,1)
  const label=month.toLocaleString('en-US',{month:'long',year:'numeric'})
  const budget=books[label] ?? (offset===0?initial:{...initial,entries:[]})
  const {names,limits,entries}=budget
  const used=names.map((_,i)=>sum(entries.filter(e=>e.id===i).map(e=>e.amount)))
  const spent=sum(used), total=sum(limits)
  function save(next:Budget){
    const updated={...books,[label]:next}
    localStorage.setItem(key,JSON.stringify(updated))
    setBooks(updated)
    dialog.current?.close()
  }
  function go(p:number){setPage(p);setQuery('');window.scrollTo(0,0)}
  function open(isExpense:boolean){
    setExpense(isExpense)
    dialog.current?.showModal()
  }
  function badge(i:number){
    const Icon=icons[i]??Wallet
    const color=colors[i%5]
    return <span className="badge" style={{background:color+'1c',color}}><Icon size={19}/></span>
  }
  const filtered=entries.filter(e=>(e.name+' '+names[e.id]).toLowerCase().includes(query.toLowerCase()))
  const action=(isExpense:boolean)=><button className="primary" onClick={()=>open(isExpense)}><Plus size={17}/>Add {isExpense?'transaction':'envelope'}</button>
  return <>
    <header><div className="wrap bar">
      <strong><span><Mail size={23}/></span>Envelope</strong>
      <nav>{pages.map((name,i)=><button key={name} className={page===i?'active':''} onClick={()=>go(i)}>{name}</button>)}</nav>
      <small>Demo data</small>
    </div></header>
    <main className="wrap">
      <section className="heading"><h1>{pages[page]}</h1>
        <div className="month"><button aria-label="Previous month" onClick={()=>setOffset(offset-1)}><ChevronLeft/></button>{label}<button aria-label="Next month" onClick={()=>setOffset(offset+1)}><ChevronRight/></button></div>
        {action(page!==1)}
      </section>
      <div className={page?'':'grid'}>
        {!page&&<>
          <article className="hero"><Landscape/><div className="balance">Available to spend<b>{money(total-spent)}</b></div>
          <div className="numbers"><div>Budgeted<b>{money(total)}</b></div><div>Spent<b>{money(spent)}</b></div></div></article>
          <article><h2>Spending by envelope</h2>
            <div className="breakdown">
              <svg viewBox="0 0 120 120" role="img" aria-label={money(spent)+' spent'}>
                <circle cx="60" cy="60" r="51" fill="none" stroke="#eef1ed" strokeWidth="14"/>
                {spent>0&&used.map((v,i)=><circle key={i} cx="60" cy="60" r="51" fill="none" stroke={colors[i%5]} strokeWidth="14" pathLength="100" strokeDasharray={Math.max(0,100*v/spent-.35)+' 100'} strokeDashoffset={-100*sum(used.slice(0,i))/spent} transform="rotate(-90 60 60)"/>)}
                <text x="60" y="60" textAnchor="middle" fontSize="19" fontWeight="bold">{Math.round(100*spent/total)}%</text>
                <text x="60" y="74" textAnchor="middle" fontSize="9" fill="#63766e">of budget</text>
              </svg>
              <div className="legend">{names.map((n,i)=><div key={i}><i style={{background:colors[i%5]}}/>{n}<b>{money(used[i])}</b></div>)}</div>
            </div>
          </article>
        </>}
        {page!==2&&<article><h2>Envelopes{!page&&<button onClick={()=>go(1)}>View all <ArrowRight/></button>}</h2>
          <div className="row labels"><span>Envelope</span><span>Spent / Budget</span><span>Available</span></div>
          {names.slice(0,page?undefined:5).map((n,i)=><div className="row" key={i}>
            <div>{badge(i)}{n}</div><div className="progress">{money(used[i])} / {money(limits[i])}<div><div style={{width:Math.min(100,100*used[i]/limits[i])+'%',background:colors[i%5]}}/></div></div>
            <b style={{color:used[i]>limits[i]?'#b24036':undefined}}>{money(limits[i]-used[i])}</b>
          </div>)}
        </article>}
        {page!==1&&<article><h2>{page?'Transactions':'Recent transactions'}{!page&&<button onClick={()=>go(2)}>View all <ArrowRight/></button>}</h2>
          {page===2&&<label className="search"><Search size={18}/><input placeholder="Search merchant or envelope" value={query} onChange={e=>setQuery(e.target.value)}/></label>}
          {filtered.slice(0,page?undefined:5).map((e,i)=><div className="tx" key={i}>{badge(e.id)}<div>{e.name}<small>{names[e.id]} · {label.slice(0,3)} {e.date}</small></div><b>−{money(e.amount)}</b></div>)}
          {!filtered.length&&<p>{query?'No matching transactions.':'No transactions this month.'}</p>}
        </article>}
      </div>
    </main>
    <dialog ref={dialog}><form key={String(expense)} onSubmit={event=>{
      event.preventDefault()
      const data=new FormData(event.currentTarget)
      const name=String(data.get('name')).trim()
      const amount=Math.round(Number(data.get('amount'))*100)
      if(!expense&&names.some(n=>n.toLowerCase()===name.toLowerCase()))return alert('This envelope already exists.')
      if(expense)save({...budget,entries:[{name,amount,id:Number(data.get('id')),date:Number(data.get('day'))},...entries].sort((a,b)=>b.date-a.date)})
      else save({...budget,names:[...names,name],limits:[...limits,amount]})
      event.currentTarget.reset()
    }}>
      <h2>Add {expense?'transaction':'envelope'}<button type="button" aria-label="Close" onClick={()=>dialog.current?.close()}><X/></button></h2>
      <p>{label} · Saved in this browser only</p>
      <label>{expense?'Merchant':'Envelope name'}<input name="name" required pattern=".*\S.*" maxLength={45}/></label>
      <label>{expense?'Expense':'Monthly budget'} ($)<input name="amount" type="number" min=".01" max="99999999" step=".01" required/></label>
      {expense&&<><label>Envelope<select name="id">{names.map((n,i)=><option key={i} value={i}>{n}</option>)}</select></label>
      <label>Day of month<input type="number" name="day" min="1" max={new Date(month.getFullYear(),month.getMonth()+1,0).getDate()} defaultValue={offset?1:day} required/></label></>}
      <button className="primary">Save {expense?'transaction':'envelope'}</button>
    </form></dialog>
  </>
}
if(typeof document !== "undefined") createRoot(document.getElementById('root')!).render(<App/>)
