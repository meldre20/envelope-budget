import {test} from 'node:test'
import assert from 'node:assert/strict'
import {setupStep} from './setup.ts'

test('setup follows saved progress, including envelopes created before funding',()=>{
  assert.equal(setupStep(null,[],[]),'balance')
  assert.equal(setupStep(null,[0],[0]),'balance')
  assert.equal(setupStep(10000,[],[]),'envelope')
  assert.equal(setupStep(10000,[0],[0]),'assign')
  assert.equal(setupStep(10000,[0,500],[0,0]),'purchase')
})

test('no assignment prompt with zero cash or after recorded spending',()=>{
  assert.equal(setupStep(0,[],[]),'envelope')
  assert.equal(setupStep(0,[0],[0]),null)
  assert.equal(setupStep(500,[0],[100]),null)
  assert.equal(setupStep(500,[100],[100]),null)
})
