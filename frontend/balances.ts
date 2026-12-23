export const usd=new Intl.NumberFormat('en-US',{style:'currency',currency:'USD'})
export const money=(cents:number)=>usd.format(cents/100)

export function balances(funds:number|null, limits:number[], entries:{id:number,amount:number}[]){
  const used=limits.map(()=>0)
  for(const entry of entries){
    if(entry.id>=0 && entry.id<used.length) used[entry.id]+=entry.amount
  }
  return balanceTotals(funds,limits,used)
}

export function balanceTotals(funds:number|null,limits:number[],used:number[]){
  const spent=used.reduce((sum,value)=>sum+value,0)
  const cash=funds===null?null:funds-spent
  const remaining=limits.map((limit,i)=>limit-used[i])
  const assigned=remaining.reduce((sum,value)=>sum+Math.max(0,value),0)
  return {used,spent,cash,remaining,unassigned:cash===null?null:cash-assigned}
}

export function cents(value:string){
  if(value.startsWith("."))value="0"+value
  if(!/^\d+(\.\d{0,2})?$/.test(value))return NaN
  const [whole,fraction='']=value.split('.')
  return Number(whole)*100+Number(fraction.padEnd(2,'0'))
}
