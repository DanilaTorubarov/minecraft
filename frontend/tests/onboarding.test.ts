import { describe, it } from 'node:test'
import assert from 'node:assert/strict'
import {
  ALL_GUIDE_STEP_IDS,
  GUIDE_COMMANDS,
  dismissOnboardingBanner,
  effectiveCompletedSteps,
  onboardingProgress,
  readOnboardingState,
  resetOnboardingState,
  toggleGuideStep,
  writeOnboardingState,
} from '../src/lib/onboarding.ts'

describe('onboarding guide helpers', () => {
  it('auto-completes link step when at least one Minecraft account is linked', () => {
    const state = resetOnboardingState()
    assert.deepEqual(effectiveCompletedSteps(state, 0), [])
    assert.deepEqual(effectiveCompletedSteps(state, 1), ['link'])
    assert.deepEqual(onboardingProgress(state, 1), {
      done: 1,
      total: ALL_GUIDE_STEP_IDS.length,
      percent: 20,
    })
  })

  it('toggles manual guide steps and preserves uniqueness', () => {
    let state = resetOnboardingState()
    state = toggleGuideStep(state, 'private')
    state = toggleGuideStep(state, 'market')
    assert.deepEqual(state.completedSteps, ['private', 'market'])
    assert.equal(onboardingProgress(state, 1).done, 3)

    state = toggleGuideStep(state, 'private')
    assert.deepEqual(state.completedSteps, ['market'])
  })

  it('persists and restores valid state while ignoring broken or unavailable storage', () => {
    const data = new Map<string, string>()
    const memoryStorage = {
      getItem: (k: string) => data.get(k) ?? null,
      setItem: (k: string, v: string) => { data.set(k, v) },
    }

    let state = toggleGuideStep(resetOnboardingState(), 'social')
    state = dismissOnboardingBanner(state)
    writeOnboardingState(state, memoryStorage)

    const loaded = readOnboardingState(memoryStorage)
    assert.equal(loaded.bannerDismissed, true)
    assert.deepEqual(loaded.completedSteps, ['social'])

    const corruptStorage = {
      getItem: () => '{not-valid-json',
    }
    assert.deepEqual(readOnboardingState(corruptStorage), {
      bannerDismissed: false,
      completedSteps: [],
    })

    const throwingStorage = {
      getItem: () => { throw new Error('blocked') },
      setItem: () => { throw new Error('blocked') },
    }
    assert.doesNotThrow(() => writeOnboardingState(state, throwingStorage))
    assert.deepEqual(readOnboardingState(throwingStorage), {
      bannerDismissed: false,
      completedSteps: [],
    })
  })

  it('includes interactive in-game /help command in command catalog', () => {
    assert.equal(GUIDE_COMMANDS.some((entry) => entry.command.startsWith('/help')), true)
  })
})
