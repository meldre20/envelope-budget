import {useEffect, useState} from 'react'
import {Mail} from 'lucide-react'

export type Entry = {import_id?:number|null, expense_id?:number|null, revision?:number|null, name:string, amount:number, id:number, date:number, account?:string, notes?:string, envelope?:string, kind?:string, details?:string}
export type Month = {
  funds:number|null
  revision:number
  envelopes: {id:number, name:string, amount:number, spent:number, lifetime:number, assigned:boolean, history:boolean}[]
  entries: Entry[]
}

export async function request(path:string, body?:object, signal?:AbortSignal) {
  const response = await fetch('/api/'+path, {
    method: body ? 'POST' : 'GET',
    headers: body ? {'Content-Type':'application/json','X-Budget':'1'} : {},
    body: JSON.stringify(body),
    signal,
    cache:'no-store',
  })
  if (!response.ok) {
    if(path.startsWith('imports/') && [400,500].includes(response.status)){
      const message=await response.text()
      if(message.startsWith('Goodbudget:'))throw new Error(message)
    }
    throw new Error(String(response.status))
  }
  return response
}

export function useBudget(month:string, demo:boolean) {
  const [state,setState] = useState<'loading'|'ready'|'locked'|'error'>('loading')
  const [data,setData] = useState<Month>({funds:null,revision:0,envelopes:[],entries:[]})
  const [loadedMonth,setLoadedMonth]=useState('')
  const [revision,setRevision] = useState(0)
  function reload(){
    setState('loading')
    setRevision(n=>n+1)
  }
  function lock(){
    setState('locked')
    setData({funds:null,revision:0,envelopes:[],entries:[]})
  }
  useEffect(()=>{
    if(demo)return
    const controller=new AbortController()
    request('budget/'+month,undefined,controller.signal)
      .then(response=>response.json())
      .then(result=>{
        if(controller.signal.aborted)return
        setLoadedMonth(month)
        setData(result)
        setState('ready')
      }).catch(error=>{
        if(controller.signal.aborted)return
        if(error.message==='401')lock()
        else setState('error')
      })
    return ()=>controller.abort()
  },[month,revision,demo])
  const ids=data.envelopes.map(e=>e.id)
  const budget={
    funds:data.funds,
    names:data.envelopes.map(e=>e.name),
    limits:data.envelopes.map(e=>e.amount),
    entries:loadedMonth!==month?[]:data.entries.map(e=>({...e,id:ids.indexOf(e.id)}))
  }
  return {state,lock,reload,budget,ids,envelopes:data.envelopes,changingMonth:!demo&&loadedMonth!==month,revision:data.revision,
    used:data.envelopes.map(e=>e.spent), lifetime:data.envelopes.map(e=>e.lifetime)}
}

export function SignIn({reload}:{reload:()=>void}){
  const [error,setError]=useState('')
  const [pending,setPending]=useState(false)
  return <main className="signin"><article>
    <strong><span><Mail/></span>Envelope</strong>
    <h1>Sign in</h1>
    <p>Enter your household password to open your budget.</p>
    <form onSubmit={async event=>{
      event.preventDefault()
      const password=new FormData(event.currentTarget).get('password')
      setPending(true)
      try {
        await request('login',{password})
        reload()
      }catch(e){
        const code=(e as Error).message
        const messages: Record<string,string> = {
          '401': 'Incorrect password.',
          '403': 'The server rejected this request. Check that the site address matches APP_ORIGIN.',
          '429': 'Too many attempts. Try again in a minute.',
        }
        setError(messages[code] ?? 'Could not sign in. Check your connection and server configuration.')
        setPending(false)
      }
    }}>
      <label>Password<input type="password" name="password" autoComplete="current-password" required autoFocus/></label>
      {error&&<p role="alert">{error}</p>}
      <button className="primary" disabled={pending}>{pending?'Signing in…':'Sign in'}</button>
    </form>
  </article></main>
}
