import {useMemo,useState,useRef} from 'react'
import {Upload,X} from 'lucide-react'
import {allocations,parseGoodbudget} from './goodbudget'
import {request} from './api'

const dollars=new Intl.NumberFormat('en-US',{style:'currency',currency:'USD'})

export function Import({done,lock}:{done:(month:string,message:string)=>void,lock:()=>void}){
  const modal=useRef<HTMLDialogElement>(null)
  const [report,setReport]=useState<{imported:number,duplicates:number,new_envelopes:number,manual_matches:number,changed_choices:number}>()
  const [text,setText]=useState('')
  const [dayFirst,setDayFirst]=useState(false)
  const [reverse,setReverse]=useState(false)
  const [changes,setChanges]=useState<Record<number,boolean>>({})
  const [page,setPage]=useState(0)
  const [busy,setBusy]=useState(false)
  const [error,setError]=useState('')
  const parsed=useMemo(()=>{
    try{return {rows:text?parseGoodbudget(text,dayFirst,reverse):[],problem:''}}
    catch(e){return {rows:[],problem:(e as Error).message}}
  },[text,dayFirst,reverse])
  const rows=parsed.rows.map((r,i)=>({...r,spending:changes[i]??r.spending}))
  const latest=rows.reduce((m,r)=>r.posted>m?r.posted:m,'').slice(0,7)
  const spending=rows.filter(r=>r.spending)
  function reset(){setReport(undefined);setPage(0);setChanges({});setError('')}
  async function save(){
    setBusy(true)
    setError('')
    try{
      if(!report){
        const result=await request('imports/goodbudget/preview',rows)
        setReport(await result.json())
        return
      }
      const response=await request('imports/goodbudget',rows)
      const {imported,duplicates}=await response.json()
      modal.current?.close()
      done(latest,`Imported ${imported} transactions. Skipped ${duplicates} previously imported rows. Showing ${latest}.`)
    }catch(e){
      const code=(e as Error).message
      if(code==='401')lock()
      else {
        const messages:Record<string,string>={
          '403':'Site address rejected. Check APP_ORIGIN.',
          '404':'Restart the backend to enable the database check.',
          '413':'File too large. Split it into smaller CSVs.',
          '422':'The server could not read the transaction fields. Restart the app and refresh the page.'
        }
        setError(code.startsWith('Goodbudget:')?code:messages[code]??('No valid response from the import service ('+code+'). Restart the app and check the database before retrying.'))
        setReport(undefined)
      }
    }finally{setBusy(false)}
  }
  return <>
    <button className="importButton" onClick={()=>modal.current?.showModal()}><Upload/>Import Goodbudget CSV</button>
    <dialog className="importer" ref={modal} onCancel={e=>{if(busy)e.preventDefault()}} onClose={e=>{const file=e.currentTarget.querySelector('input');if(file)file.value='';reset();setText('');setReverse(false);setDayFirst(false)}}>
      <h2>Import from Goodbudget<button disabled={busy} aria-label="Close import" onClick={()=>modal.current?.close()}><X/></button></h2>
      <p>Choose the Export CSV file from your Goodbudget transactions list. Review it here before saving.</p>
      <input type="file" aria-label="Goodbudget CSV" accept=".csv,text/csv" disabled={busy} onChange={async e=>{
        const file=e.target.files?.[0]

        if(!file)return
        reset();setText('')
        if(file.size>8*1024*1024)return setError('Choose a CSV smaller than 8 MB.')
        setBusy(true)
        try{const data=new TextDecoder('utf-8',{fatal:true}).decode(await file.arrayBuffer())
          if(!data.trim())setError('This file is empty.')
          else setText(data)
        }catch{setError('Could not read file. Save it as UTF-8 CSV and try again.')}
        finally{setBusy(false)}
      }}/>
      {text&&<div className="options">
        <label>Date order<select disabled={busy} value={Number(dayFirst)} onChange={e=>{reset();setDayFirst(e.target.value==='1')}}><option value="0">Month / day / year</option><option value="1">Day / month / year</option></select></label>
        <label>Expenses in file<select disabled={busy} value={Number(reverse)} onChange={e=>{reset();setReverse(e.target.value==='1')}}><option value="0">Negative amounts</option><option value="1">Positive amounts</option></select></label>
      </div>}
      {(error||parsed.problem)&&<p role="alert">{error||parsed.problem}</p>}
      {!!rows.length&&<>
        <b>{rows.length} rows · {dollars.format(-spending.reduce((s,r)=>s+r.cents,0)/100)} spending before duplicates</b>
        <p>{new Set(spending.map(r=>r.envelope)).size} spending envelopes · {rows.filter(r=>r.transfer).length} transfer rows · {rows.flatMap(allocations).length} funding allocations. Allocations are saved as details, not monthly limits.</p>
        <p>Only checked expenses count toward spending. Unchecked rows stay in history. New spending envelopes start at $0. Existing limits are preserved.</p>
        <div className="csv"><table><thead><tr><th>Spend</th><th>Date</th><th>Name / Account</th><th>Envelope</th><th>Amount</th></tr></thead>
        <tbody>{rows.slice(page*25,page*25+25).map((r,i)=><tr key={i}>
          <td><input type="checkbox" aria-label={'Count as spending: '+r.name} checked={r.spending} disabled={busy||r.cents>=0||!r.envelope} onChange={e=>{setReport(undefined);setChanges({...changes,[page*25+i]:e.target.checked})}}/></td>
          <td>{r.posted}</td><td>{r.name}<small>{[r.account,r.kind,r.transfer?'Envelope transfer':'',r.notes].filter(Boolean).join(' · ')}</small></td><td>{r.envelope||allocations(r).map(a=>a.name+' '+dollars.format(a.cents/100)).join(' · ')||r.details||'—'}</td><td>{dollars.format(r.cents/100)}</td>
        </tr>)}</tbody></table></div>
        {rows.length>25&&<div className="options"><button disabled={!page} onClick={()=>setPage(page-1)}>Previous</button>Page {page+1} of {Math.ceil(rows.length/25)}<button disabled={(page+1)*25>=rows.length} onClick={()=>setPage(page+1)}>Next</button></div>}
        {report&&<div role="status">
          <p><b>{report.imported} new rows · {report.duplicates} already imported · {report.new_envelopes} monthly envelopes to create</b></p>
          {!!report.manual_matches&&<p role="alert">{report.manual_matches} possible matches with manual expenses. Remove overlapping rows from a copy of the CSV to avoid double counting.</p>}
          {!!report.changed_choices&&<p role="alert">{report.changed_choices} saved rows have different spending choices. Existing choices will be kept.</p>}
        </div>}
        <button className="primary" disabled={busy} onClick={save}>{busy?'Working…':report?'Import history':'Check database'}</button>
      </>}
    </dialog>
  </>
}
