import {test} from 'node:test'
import assert from 'node:assert/strict'
import {balances,cents} from './balances.ts'

test('enter a current balance without counting earlier spending twice',()=>{
  const entries=[{id:0,amount:2500},{id:-1,amount:-12000}]
  const old=balances(null,[0],entries)
  assert.equal(old.cash,null)
  assert.equal(old.unassigned,null)
  const result=balances(10000+old.spent,[5000+old.spent],entries)
  assert.equal(result.cash,10000)
  assert.equal(result.unassigned,5000)
  assert.deepEqual(result.remaining,[5000])
})
test('spending reduces cash and its envelope once, reassigning does not spend cash',()=>{
  const purchase=[{id:0,amount:1234}]
  const before=balances(10000,[5000,3000],[])
  const after=balances(10000,[5000,3000],purchase)
  assert.equal(after.cash,8766)
  assert.equal(after.unassigned,before.unassigned)
  assert.deepEqual(after.remaining,[3766,3000])
  const moved=balances(10000,[4000,4000],purchase)
  assert.equal(moved.cash,after.cash)
  assert.deepEqual(moved.remaining,[2766,4000])
})
test('spending past zero reduces net envelope money and leaves unassigned cash unchanged',()=>{
  const result=balances(10000,[1000,8500],[{id:0,amount:1800}])
  assert.equal(result.cash,8200)
  assert.equal(result.assigned,7700)
  assert.equal(result.unassigned,500)
  assert.deepEqual(result.remaining,[-800,8500])
})
test('zero and exact decimal amounts',()=>{
  assert.equal(cents('0.29'),29)
  assert.equal(cents('7.1'),710)
  assert.equal(cents('0'),0)
  assert.ok(Number.isNaN(cents('2.001')))
  assert.equal(balances(0,[],[]).cash,0)
})

test('correcting a purchase moves spending without changing unassigned cash',()=>{
  const before=balances(10000,[3000,5000],[{id:0,amount:3500}])
  assert.deepEqual(before.remaining,[-500,5000])
  assert.equal(before.cash,6500)
  assert.equal(before.unassigned,2000)
  const after=balances(10000,[3000,5000],[{id:1,amount:2250}])
  assert.deepEqual(after.remaining,[3000,2750])
  assert.equal(after.cash,7750)
  assert.equal(after.unassigned,2000)
})

test('deleting expenses restores cash and envelope money together',()=>{
  const entries=[{id:0,amount:4000},{id:1,amount:500},{id:-1,amount:-200}]
  const before=balances(10000,[3000,5000],entries)
  const after=balances(10000,[3000,5000],entries.slice(2))
  assert.equal(after.cash-before.cash,4500)
  assert.deepEqual(after.remaining,[3000,5000])
  assert.equal(after.unassigned,before.unassigned)
  assert.equal(after.assigned-before.assigned,4500)
})

test('a purchase in an empty envelope keeps a fully assigned budget balanced',()=>{
  const result=balances(10000,[10000,0],[{id:1,amount:1250}])
  assert.equal(result.cash,8750)
  assert.equal(result.assigned,8750)
  assert.deepEqual(result.remaining,[10000,-1250])
  assert.equal(result.unassigned,0)
})
