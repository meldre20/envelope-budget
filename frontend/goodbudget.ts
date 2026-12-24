export type Row = {
  posted:string, name:string, account:string, envelope:string, notes:string,
  kind:string, cents:number, spending:boolean, details?:string, transfer?:boolean
}

// Keep quoted commas, line breaks and doubled quotes in exported notes.
function records(text:string) {
  const rows:string[][]=[]
  let row:string[]=[], field='', quoted=false, closed=false
  for(let i=0;i<=text.length;i++){
    const c=text[i]??'\n'
    if(quoted){
      if(c!=='"') field+=c
      else if(text[i+1]==='"'){field+='"';i++}
      else {quoted=false;closed=true}
    }else if(c===','||c==='\n'||c==='\r'){
      row.push(field.trim())
      field='';closed=false
      if(row.length>128)throw Error('Too many columns. Select a Goodbudget CSV.')
      if(c!==','){
        if(row.some(Boolean))rows.push(row)
        row=[]
        if(c==='\r'&&text[i+1]==='\n')i++
      }
    }else if(c==='"'&&!field&&!closed)quoted=true
    else if(closed && /\s/.test(c))continue
    else if(closed||c==='"')throw Error('Unexpected quote near record '+(rows.length+1))
    else field+=c
  }
  if(quoted)throw Error('Unclosed quotation mark in CSV.')
  return rows
}

function date(value:string,dayFirst:boolean){
  const parts=value.match(/^(\d{1,4})[./-](\d{1,2})[./-](\d{1,4})$/)
  if(!parts)throw Error('Unrecognized date')
  const [,a,b,c]=parts
  const [year,month,day]=a.length===4?[a,b,c]:dayFirst?[c,b,a]:[c,a,b]
  const iso=[year.length===2?'20'+year:year,month.padStart(2,'0'),day.padStart(2,'0')].join('-')
  const parsed=new Date(iso+'T00:00:00Z')
  if(!Number.isFinite(+parsed)||parsed.toISOString().slice(0,10)!==iso||iso.startsWith('0000'))throw Error('Invalid date')
  return iso
}

function amount(value:string){
  const match=value.replace(/^\((.*)\)$/,'-$1').replace(/^\$([+-])/,'$1$').match(/^([+-]?)\$?(\d+|\d{1,3}(?:,\d{3})+)(?:\.(\d{1,2}))?$/)
  if(!match)throw Error('Expected a dollar amount with up to two decimal places')
  const cents=Number(match[2].replaceAll(',',''))*100+Number((match[3]??'').padEnd(2,'0'))
  if(cents>9999999900)throw Error('Amount exceeds the supported limit')
  return match[1]==='-'?-cents:cents
}

export function parseGoodbudget(text:string,dayFirst=false,reverse=false):Row[]{
  const [header,...rows]=records(text.replace(/^\uFEFF/,''))
  if(!rows.length)throw Error('No transactions found. Choose a CSV with a header row.')
  if(rows.length>50000)throw Error('Import up to 50,000 rows at a time.')
  const columns=header.map(h=>h.toLowerCase().replace(/[^a-z]/g,''))
  const find=(...keys:string[])=>columns.findIndex(c=>keys.includes(c))
  const when=find('date','transactiondate'), money=find('amount','amountusd','transactionamount')
  const who=find('name','payee','merchant','description','transactionname')
  const env=find('envelope','envelopename','category'), acct=find('account','accountname')
  const memo=find('notes','note','memo'), type=find('type','transactiontype')
  if([when,money,who,env].includes(-1))throw Error('Expected Date, Name or Payee, Envelope, and Amount columns.')
  const detailsIndex=find('details')
  const result:Row[]=rows.map((row,i)=>{
    try{
      if(row.length!==header.length)throw Error('Column count differs from header')
      const posted=date(row[when],dayFirst)
      const cents=amount(row[money])*(reverse?-1:1)
      const envelope=row[env], account=row[acct]??'', notes=row[memo]??'', kind=row[type]??''
      const name=row[who]||kind||'Unnamed transaction'
      if([name,envelope,account,kind].some(s=>s.length>256)||new TextEncoder().encode(notes).length>8192||row.some(s=>s.includes('\0')))throw Error('Invalid or oversized field')
      const internal=/transfer|fill envelope|envelope fill|income|adjustment|starting balance|debt payment|credit card payment|allocation/i.test(kind+' '+name)
      const spending=cents<0 && !!envelope && !internal && !/^(unallocated|income)$/i.test(envelope)
      const details=row[detailsIndex]??''
      if(new TextEncoder().encode(details).length>8192)throw Error('Oversized details field')
      return {posted,cents,name,envelope,account,notes,kind,spending,...(details?{details}:{})}
    }catch(e){throw Error('Record '+(i+2)+': '+(e as Error).message)}
  })

  // Goodbudget exports both legs of an envelope transfer without an account.
  // Match by value and date as the transaction name can be customized.
  const groups=new Map<string,Row[]>()
  if(acct>=0)for(const r of result){
    if(r.account||!r.envelope||!r.cents||r.details)continue
    const key=JSON.stringify([r.posted,r.name,Math.abs(r.cents)])
    const group=groups.get(key)??[]
    group.push(r)
    groups.set(key,group)
  }
  for(const group of groups.values()){
    if(group.reduce((sum,r)=>sum+r.cents,0)!==0)continue
    for(const r of group){r.transfer=true;r.spending=false}
  }
  return result
}

export function allocations(row:Row){
  if(!row.details||row.envelope||row.cents<=0)return []
  try{
    const parts=row.details.split('||').map(part=>{
      const [name,value,...rest]=part.split('|')
      if(!name||!value||rest.length)throw Error()
      return {name,cents:amount(value)}
    })
    return parts.reduce((sum,p)=>sum+p.cents,0)===row.cents?parts:[]
  }catch{return []}
}
