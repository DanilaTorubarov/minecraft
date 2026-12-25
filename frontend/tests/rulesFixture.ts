import { readFileSync } from 'node:fs'
import type { GameRules } from '../src/lib/rules.ts'

/** The backend's own answer: a backend test keeps this file equal to `game_rules()`. */
export const rules = JSON.parse(
  readFileSync(new URL('../../plugin/src/main/resources/game-rules.json', import.meta.url), 'utf8'),
) as GameRules
