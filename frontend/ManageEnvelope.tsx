import {useEffect,useRef,useState} from 'react'
import {Trash2,X} from 'lucide-react'

type Props={
  current:string
  assigned:boolean
  history:boolean
  close:()=>void
  submit:(name:string|null)=>Promise<void>
}

export function ManageEnvelope({current,assigned,history,close,submit}:Props){
  const dialog=useRef<HTMLDialogElement>(null)
  const [name,setName]=useState(current)
  const [confirm,setConfirm]=useState(false)
  const [pending,setPending]=useState(false)
  const [error,setError]=useState('')
  useEffect(()=>{dialog.current?.showModal()},[])
  async function apply(next:string|null){
    if(pending)return
    setPending(true)
    setError('')
    try{await submit(next)}
    catch(e){
      const code=(e as Error).message
      if(next===null)setConfirm(false)
      if(code==='409')setError(next===null?'This envelope now has transaction history. Refresh to see the changes.':'That name is in use or reserved for earlier imports.')
      else if(code==='412')setError('This envelope changed in another session. Refresh and try again.')
      else if(code==='422')setError('Money has been assigned to this envelope. Refresh before trying again.')
      else setError('Could not save. Check your connection and try again.')
      setPending(false)
    }
  }
  return <dialog ref={dialog} className="manageEnvelope" aria-labelledby="manageTitle" onCancel={e=>{if(pending)e.preventDefault()}} onClose={close}>
    <h2 id="manageTitle">{confirm?'Delete envelope?':'Manage envelope'}
      <button aria-label="Close" disabled={pending} onClick={close}><X/></button>
    </h2>
    {confirm?<div>
      <p>Delete <b>{current}</b> from all months? You can’t undo this in the app.</p>
      <div className="editActions">
        <button autoFocus disabled={pending} onClick={()=>setConfirm(false)}>Cancel</button>
        <button className="primary danger" disabled={pending} onClick={()=>apply(null)}>Delete envelope</button>
      </div>
    </div>:<>
      <form onSubmit={e=>{e.preventDefault();if(name.trim()&&name.trim()!==current)void apply(name.trim())}}>
        <label>Envelope name<input required maxLength={256} value={name} disabled={pending} onChange={e=>{setName(e.target.value);setError('')}}/></label>
        <p>Renaming updates this envelope across all months and keeps its transactions together.</p>
        {error&&<p role="alert">{error}</p>}
        <div className="editActions">
          <button type="button" disabled={pending} onClick={close}>Cancel</button>
          <button className="primary" disabled={pending||!name.trim()||name.trim()===current}>Save name</button>
        </div>
      </form>
      <section>
        <button className="deleteOne" disabled={pending||assigned||history} aria-describedby="deleteReason"
          onClick={()=>{setError('');setConfirm(true)}}><Trash2/>Delete envelope</button>
        <p id="deleteReason">{history?'This envelope has transaction history, which prevents deletion even if its balance is zero.':assigned?'Money is assigned to this envelope. Use Assign money to move it out before deleting.':'This envelope has no assignments or transaction history.'}</p>
      </section>
    </>}
  </dialog>
}
