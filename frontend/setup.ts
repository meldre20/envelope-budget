// Use lifetime spending so browsing an empty month never restarts the guide.
export function setupStep(cash:number|null, limits:number[], lifetime:number[]){
  if(cash===null)return 'balance'
  if(!limits.length)return 'envelope'
  if(lifetime.some(value=>value>0))return null
  if(limits.some(value=>value>0))return 'purchase'
  return cash>0?'assign':null
}
