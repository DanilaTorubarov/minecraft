import { describe, it } from 'node:test'
import assert from 'node:assert/strict'
import {
  ALL_GUIDE_STEP_IDS,
  GUIDE_COMMANDS,
  GUIDE_STEPS,
  GUIDE_TOPICS,
  commandLabel,
  commandToCopy,
  dismissOnboardingBanner,
  effectiveCompletedSteps,
  onboardingProgress,
  readOnboardingState,
  resetOnboardingState,
  toggleGuideStep,
  writeOnboardingState,
} from '../src/lib/onboarding.ts'
import { TRANSLATIONS } from '../src/lib/i18n.ts'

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
    state = toggleGuideStep(state, 'mine')
    assert.deepEqual(state.completedSteps, ['private', 'mine'])
    assert.equal(onboardingProgress(state, 1).done, 3)

    state = toggleGuideStep(state, 'private')
    assert.deepEqual(state.completedSteps, ['mine'])
  })

  it('persists and restores valid state while ignoring broken or unavailable storage', () => {
    const data = new Map<string, string>()
    const memoryStorage = {
      getItem: (k: string) => data.get(k) ?? null,
      setItem: (k: string, v: string) => { data.set(k, v) },
    }

    let state = toggleGuideStep(resetOnboardingState(), 'home')
    state = dismissOnboardingBanner(state)
    writeOnboardingState(state, memoryStorage)

    const loaded = readOnboardingState(memoryStorage)
    assert.equal(loaded.bannerDismissed, true)
    assert.deepEqual(loaded.completedSteps, ['home'])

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

  it('has every text of every step, topic and command in both languages', () => {
    const ids = new Set(GUIDE_COMMANDS.map((entry) => entry.id))
    assert.equal(ids.size, GUIDE_COMMANDS.length)
    assert.deepEqual(GUIDE_STEPS.map((step) => step.id), ALL_GUIDE_STEP_IDS)
    for (const locale of ['ru', 'en'] as const) {
      const texts = TRANSLATIONS[locale]
      const need = [
        ...GUIDE_STEPS.flatMap(({ id }) => ['title', 'what', 'how'].map((part) => `guide.step.${id}.${part}`)),
        ...GUIDE_TOPICS.flatMap(({ id }) => ['title', 'short', 'what', 'how', 'tips'].map((part) => `guide.topic.${id}.${part}`)),
        ...[...GUIDE_STEPS, ...GUIDE_TOPICS].flatMap((entry) => entry.actions.map((action) => `guide.open.${action}`)),
        ...GUIDE_COMMANDS.flatMap((entry) => [`guide.cmd.${entry.id}`, `guide.cat.${entry.category}`]),
      ]
      assert.deepEqual(need.filter((key) => !texts[key]), [])
    }
    for (const entry of [...GUIDE_STEPS, ...GUIDE_TOPICS]) {
      assert.deepEqual(entry.commands.filter((id) => !ids.has(id)), [], entry.id)
    }
    // A list has the same entries in both languages, and every command is closed.
    for (const [key, en] of Object.entries(TRANSLATIONS.en).filter(([name]) => name.startsWith('guide.'))) {
      const translated = TRANSLATIONS.ru[key]
      assert.equal(translated.split('\n').length, en.split('\n').length, key)
      for (const text of [en, translated]) assert.equal(text.split('`').length % 2, 1, key)
    }
  })

  it('translates placeholders and copies only the fixed part of a command', () => {
    assert.equal(commandLabel('/tell <player> <message>', true), '/tell <игрок> <сообщение>')
    assert.ok(GUIDE_COMMANDS.every((entry) => !/<[a-z ]+>/.test(commandLabel(entry.command, true))))
    assert.equal(commandToCopy('/tell <player> <message>'), '/tell ')
    assert.equal(commandToCopy('/clan ally|enemy|neutral <tag>'), '/clan ')
    assert.equal(commandToCopy('/spawn'), '/spawn')
  })

  it('includes interactive in-game /help command in command catalog', () => {
    assert.equal(GUIDE_COMMANDS.some((entry) => entry.command.startsWith('/help')), true)
  })
})
