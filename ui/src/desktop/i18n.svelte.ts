import { counter, speaker } from '../dash/speech.svelte'
import { words, type Key } from './words'

export type { Key }
export const t = speaker<Key>(words)
/** «3 файли» */
export const files = (n: number) => counter<Key>(words)('files', n)
