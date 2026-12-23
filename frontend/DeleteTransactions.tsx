import {useEffect,useRef,useState} from 'react'
import type {Entry} from './api'
import {money} from './balances'

type Props={
  rows:Entry[]
  month:string
  cancel:()=>void
  remove:()=>Promise<void>
}

export function DeleteTransactions({rows,month,cancel,remove}:Props){
  const modal=useRef<HTMLDialogElement>(null)
  const [pending,setPending]=useState(false)
  const [error,setError]=useState('')
  useEffect(()=>{modal.current?.showModal()},[])
  const spending=rows.filter(r=>r.id>=0).reduce((sum,r)=>sum+r.amount,0)
  return <dialog ref={modal} aria-labelledby="delete-title" onCancel={e=>{if(pending)e.preventDefault()}} onClose={cancel}>
    <h2 id="delete-title">Delete {rows.length===1?'this transaction':rows.length+' transactions'}?</h2>
    <p>{month} · {rows.length===1?rows[0].name:rows.slice(0,3).map(r=>r.name).join(', ')+(rows.length>3?'…':'')}</p>
    <p>{spending?money(spending)+' will be removed from spending.':'These rows have no effect on spending.'} This cannot be undone in the app.</p>
    {rows.some(r=>r.import_id!=null)&&<p>Reimporting the same Goodbudget rows won’t restore them.</p>}
    {error&&<p role="alert">{error}</p>}
    <div className="editActions">
      <button autoFocus disabled={pending} onClick={cancel}>Cancel</button>
      <button className="primary danger" disabled={pending} onClick={async()=>{
        setPending(true)
        try{await remove()}
        catch(e){
          setPending(false)
          setError((e as Error).message==='409'?'Selection changed. Nothing was deleted. Refresh and select again.':'Could not confirm deletion. Refresh before retrying.')
        }
      }}>{pending?'Deleting…':rows.length===1?'Delete transaction':'Delete '+rows.length}</button>
    </div>
  </dialog>
}
