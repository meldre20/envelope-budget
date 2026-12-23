import {useEffect,useRef,useState} from 'react'
import {X} from 'lucide-react'
import type {Entry} from './api'
import {cents} from './balances'

type Choice={id:number,name:string}
type Props={
  entry:Entry
  period:string
  initial:Choice[]
  load:(month:string)=>Promise<Choice[]>
  save:(month:string,entry:Entry)=>Promise<void>
  onDelete:()=>void
  close:()=>void
  lock:()=>void
}

export function EditPurchase({entry,period,initial,load,save,onDelete,close,lock}:Props){
  const imported=entry.import_id!=null
  const [direction,setDirection]=useState(entry.amount<0?'credit':'debit')
  const [spending,setSpending]=useState(entry.id>=0)
  const modal=useRef<HTMLDialogElement>(null)
  const [date,setDate]=useState(period+'-'+String(entry.date).padStart(2,'0'))
  const [options,setOptions]=useState(initial)
  const [selected,setSelected]=useState(String(initial[entry.id]?.id??''))
  const [error,setError]=useState('')
  const [pending,setPending]=useState(false)
  const [loading,setLoading]=useState(false)
  const month=date.slice(0,7)
  useEffect(()=>{modal.current?.showModal()},[])
  useEffect(()=>{
    let active=true
    if(!month)return
    setError('')
    setLoading(true)
    const current=initial[entry.id]
    const choices=month===period?Promise.resolve(initial):load(month)
    choices.then(items=>{
      if(!active)return
      setOptions(items)
      const match=items.find(item=>item.name.toLowerCase()===(current?.name??entry.envelope??'').toLowerCase())
      setSelected(match?String(match.id):'')
    }).catch(e=>{
      if(!active)return
      if(e.message==='401')return lock()
      setOptions([])
      setError('Could not load envelopes. Check your connection and select the date again.')
    }).finally(()=>{if(active)setLoading(false)})
    return ()=>{active=false}
  },[month])

  return <dialog ref={modal} aria-labelledby="edit-title" onClose={close} onCancel={e=>{if(pending)e.preventDefault()}}>
    <form onSubmit={async event=>{
      event.preventDefault()
      if(loading||pending||(spending&&!selected))return
      const data=new FormData(event.currentTarget)
      const name=String(data.get('merchant')).trim()
      const amount=cents(String(data.get('amount')))
      if(!name||!Number.isSafeInteger(amount)||(amount===0&&spending)){
        setError('Enter a name and a valid amount with up to two decimal places.')
        return
      }
      setPending(true)
      setError('')
      try{
        await save(month,{
          name,amount:direction==='credit'?-amount:amount,id:spending?Number(selected):-1,date:Number(date.slice(8)),
          ...(imported?{account:String(data.get('account')),notes:String(data.get('notes')),envelope:String(data.get('envelope')??'')}:{})
        })
      }catch(e){
        const code=(e as Error).message
        if(code==='401')return lock()
        setError(code==='409'?'The transaction or envelope changed. Refresh before editing again.':'Could not save your changes. Check the values and try again.')
        setPending(false)
      }
    }}>
      <h2 id="edit-title">Edit transaction<button type="button" disabled={pending} aria-label="Close" onClick={close}><X/></button></h2>
      <fieldset className="editFields" disabled={pending}>
        <label>{imported?'Name':'Merchant'}<input name="merchant" required maxLength={imported?256:45} defaultValue={entry.name}/></label>
        {imported&&<label>Direction<select value={direction} onChange={e=>{
          setDirection(e.target.value)
          if(e.target.value==='credit')setSpending(false)
        }}><option value="debit">Money out (−)</option><option value="credit">Money in (+)</option></select></label>}
        <label>Amount ($)<input name="amount" type="number" min={spending?'.01':'0'} max="99999999" step=".01" required defaultValue={(Math.abs(entry.amount)/100).toFixed(2)}/></label>
        <label>Date<input type="date" min="1000-01-01" max="9999-12-31" required value={date} onChange={e=>setDate(e.target.value)}/></label>
        {imported&&<>
          <label>Account<input name="account" maxLength={256} defaultValue={entry.account}/></label>
          <label>Notes<textarea name="notes" maxLength={8192} defaultValue={entry.notes}/></label>
          <label className="checkLabel"><input type="checkbox" checked={spending} disabled={direction==='credit'} onChange={e=>setSpending(e.target.checked)}/>Count as spending</label>
          {!spending&&<><p>History only. This transaction won’t change cash or envelope balances.</p>
          <label>Envelope label<input name="envelope" maxLength={256} defaultValue={entry.envelope}/></label></>}
        </>}
        {spending&&<label>Envelope<select required disabled={loading||!month} value={selected} onChange={e=>setSelected(e.target.value)}>
          <option value="">{loading?'Loading…':'Choose an envelope'}</option>
          {options.map(item=><option key={item.id} value={item.id}>{item.name}</option>)}
        </select></label>}
        {spending&&month&&month!==period&&!loading&&!error&&<p>{options.length?'This moves the transaction to '+month+' and updates both months.':'Create an envelope in '+month+' before moving this transaction.'}</p>}
      </fieldset>
      {error&&<p role="alert">{error}</p>}
      <div className="editActions">
        <button className="deleteOne" type="button" disabled={pending} onClick={onDelete}>Delete</button>
        <button type="button" disabled={pending} onClick={close}>Cancel</button>
      <button className="primary" disabled={loading||pending||(spending&&!selected)||!date}>{pending?'Saving…':'Save changes'}</button></div>
    </form>
  </dialog>
}
