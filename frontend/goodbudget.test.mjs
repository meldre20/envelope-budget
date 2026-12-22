import {test} from 'node:test'
import assert from 'node:assert/strict'
import {parseGoodbudget} from './goodbudget.ts'

const head='Date,Envelope,Account,Name,Notes,Amount\r\n'
test('preserve CSV quoting, money, and repeat purchases',()=>{
  const line='12/21/2026,Food,Visa,"Shop, Inc.","A ""note""\ncontinued","-$1,234.50"\r\n'
  const result=parseGoodbudget('\uFEFF'+head+line+line)
  assert.equal(result.length,2)
  assert.deepEqual(result[0],{posted:'2026-12-21',name:'Shop, Inc.',notes:'A "note"\ncontinued',account:'Visa',kind:'',envelope:'Food',cents:-123450,spending:true})
  assert.deepEqual(result[0],result[1])
})
test('preserve credits, transfers, and uncategorized activity outside spending',()=>{
  const entries=parseGoodbudget(head+'2026-01-01,Food,Card,Refund,,1.05\n2026-01-02,Food,Checking,Transfer,,-50\n2026-01-03,,Card,Other,,-12')
  assert.deepEqual(entries.map(r=>r.cents),[105,-5000,-1200])
  assert.ok(entries.every(r=>!r.spending))
})
test('reordered columns, date order and alternative sign conventions',()=>{
  const [entry]=parseGoodbudget('Payee,Amount,Date,Envelope\nStore,10.5,25/12/2026,Gifts',true,true)
  assert.equal(entry.posted,'2026-12-25')
  assert.equal(entry.cents,-1050)
  assert.ok(entry.spending)
})
test('reject malformed records before saving',()=>{
  for(const line of ['02/29/2026,Food,Cash,Shop,,-5','01/10/2026,Food,Cash,Shop,,1.001','01/10/2026,Food,Cash,Shop,"bad,-5','01/10/2026,Food,Cash,Shop,-5'])
    assert.throws(()=>parseGoodbudget(head+line))
})

test('Goodbudget funding details and custom transfer names',async()=>{
  const {allocations}=await import('./goodbudget.ts')
  const csv='Date,Envelope,Account,Name,Notes,"Check #",Amount,Status,Details\n'+
    '12/22/2026,,Checking,Deposit,,,100.00,,Food|75.00||Savings|25.00\n'+
    '12/22/2026,[Available],,Custom move,,,-10.00,,\n'+
    '12/22/2026,Food,,Custom move,,,10.00,,\n'+
    '12/22/2026,Food,Checking,Shop,,,-10.00,,'
  const rows=parseGoodbudget(csv)
  assert.deepEqual(allocations(rows[0]),[{name:'Food',cents:7500},{name:'Savings',cents:2500}])
  assert.deepEqual(rows.map(r=>r.spending),[false,false,false,true])
  assert.equal(rows.filter(r=>r.transfer).length,2)
})
