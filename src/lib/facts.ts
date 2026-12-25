/* What a person looks for first in a text. Found on this computer with plain rules, without a model. */

export interface Fact { kind: 'date' | 'money' | 'mail' | 'link' | 'phone'; items: string[] }
const MONTH = '(?:jan(?:uary|vier)?|feb(?:ruary)?|f[ée]v(?:rier)?|mar(?:ch|s)?|apr(?:il)?|avr(?:il)?|may|mai|june?|juin|july?|juil(?:let)?|aug(?:ust)?|ao[ûu]t|sep(?:t(?:ember|embre)?)?|oct(?:ober|obre)?|nov(?:ember|embre)?|d[ée]c(?:ember|embre)?)'
const RULES: [Fact['kind'], RegExp][] = [
  ['mail', /[\w.+-]+@[\w-]+(?:\.[\w-]+)+/g],
  ['link', /https?:\/\/[^\s<>"')\]]+/g],
  ['date', new RegExp(`\\b\\d{1,2}(?:st|nd|rd|th|er)?\\.? ${MONTH}\\.?,? \\d{4}\\b|\\b${MONTH}\\.? \\d{1,2}(?:st|nd|rd|th)?,? \\d{4}\\b|\\b\\d{4}-\\d{2}-\\d{2}\\b|\\b\\d{1,2}[./]\\d{1,2}[./]\\d{4}\\b`, 'gi')],
  ['money', /(?:[$€£¥]|\b(?:RWF|USD|EUR|GBP|KES|UGX|TZS|ZAR|CHF|Frw|FRw))\s?\d[\d., ]*\d(?:\s?(?:million|billion|bn|m|k))?\b|\b\d[\d., ]*\d?\s?(?:€|£|RWF|USD|EUR|GBP|KES|UGX|TZS|ZAR|CHF|Frw|FRw|francs?|dollars?|euros?)(?![A-Za-z])/g],
  ['phone', /(?<![\d.,/-])\+\d[\d ()-]{7,16}\d(?![\d])/g],
]
const SMALL = new Set('about above after again against also always among another because been before being below between both cannot could does doing down during each every first from further have having here herself himself into itself just more most much must myself never only other ourselves over same shall should since some such than that their them themselves then there these they this those through under until very were what when where which while will with within without would your yours alors aussi autre autres avant avec avoir cette ceux chaque comme dans depuis donc elle elles encore entre être leur leurs mais même moins nous notre peut plus pour quand quel quelle sans sera ses sont sous sur tous tout toute toutes très vers votre vous page slide sheet https http www com'.split(' '))

export function facts(text: string): { words: number; list: Fact[]; often: string[] } {
  const part = text.slice(0, 200_000), words = part.match(/[\p{L}\p{N}][\p{L}\p{N}'’-]*/gu) ?? []
  const list = RULES.map(([kind, re]): Fact => ({ kind, items: [...new Set((part.match(re) ?? []).map((x) => x.trim().replace(/[.,]+$/, '')))].filter((x) => kind !== 'money' || /\d/.test(x)).slice(0, 40) })).filter((f) => f.items.length)
  const n = new Map<string, number>()
  for (const w of words) { const l = w.toLowerCase(); if (l.length > 4 && !SMALL.has(l) && !/\d/.test(l)) n.set(l, (n.get(l) ?? 0) + 1) }
  return { words: words.length, list, often: [...n].filter((x) => x[1] > 2).sort((a, b) => b[1] - a[1]).slice(0, 8).map((x) => x[0]) }
}

/** The number in a cell of a table, in English or continental writing. Null for anything else, also for dates. */
export function numberIn(s: string): number | null {
  const x = s.trim().replace(/^[$€£¥]\s?|\s?(?:[$€£¥%]|RWF|USD|EUR|GBP)$/g, '').replace(/[\s\u00a0']/g, '')
  if (!/^-?[\d.,]+$/.test(x) || !/\d/.test(x) || x.length > 18) return null
  const comma = x.lastIndexOf(','), dot = x.lastIndexOf('.')
  let y = x
  if (comma >= 0 && dot >= 0) y = comma > dot ? x.replaceAll('.', '').replace(',', '.') : x.replaceAll(',', '')
  else if (comma >= 0) y = /^-?\d{1,3}(?:,\d{3})+$/.test(x) ? x.replaceAll(',', '') : x.replace(',', '.')
  else if (/^-?\d{1,3}(?:\.\d{3}){2,}$/.test(x)) y = x.replaceAll('.', '')
  const n = Number(y)
  return Number.isFinite(n) ? n : null
}
/** Sorts numbers as numbers and words as words. Empty cells stay at the end. */
export function sortRows(rows: string[][], c: number, down: boolean): string[][] {
  const k = down ? -1 : 1
  return rows.map((r) => ({ r, s: r[c] ?? '', n: numberIn(r[c] ?? '') })).sort((a, b) => {
    if (!a.s || !b.s) return +!a.s - +!b.s
    if (a.n != null && b.n != null) return (a.n - b.n) * k
    return (a.n != null ? -1 : b.n != null ? 1 : a.s.localeCompare(b.s, undefined, { numeric: true, sensitivity: 'base' })) * k
  }).map((x) => x.r)
}
export function statsOf(cells: string[]): { numbers: number; sum: number; min: number; max: number; different: number; values: number[] } {
  const full = cells.filter((c) => c.trim()), values = full.map(numberIn).filter((n): n is number => n != null)
  // A column of words with a few numbers in it has no useful sum.
  const real = values.length >= full.length * 0.6 ? values : []
  return { numbers: real.length, sum: real.reduce((a, b) => a + b, 0), min: real.reduce((a, b) => Math.min(a, b), Infinity), max: real.reduce((a, b) => Math.max(a, b), -Infinity), different: new Set(full).size, values: real }
}

/** A place where the searched words stand: the page if the file has pages, and the how manieth on it. */
export interface Place { page: number; nth: number; before: string; hit: string; after: string }
export function places(text: string, find: string, most = 500): Place[] {
  const q = find.trim().toLowerCase()
  if (q.length < 2) return []
  const low = text.toLowerCase(), marks = [...text.matchAll(/^\[(?:Page|Slide) (\d+)\]$/gm)].map((m) => ({ at: m.index, page: +m[1], end: m.index + m[0].length })), out: Place[] = []
  let k = -1, nth = 0
  for (let i = low.indexOf(q); i >= 0 && out.length < most; i = low.indexOf(q, i + q.length)) {
    while (marks[k + 1] && marks[k + 1].at <= i) { k++; nth = 0 }
    // The mark of a page is not a part of the file.
    if (marks[k] && i < marks[k].end) continue
    const from = Math.max(marks[k]?.end ?? 0, i - 34), line = (s: string) => s.replace(/\s+/g, ' ')
    out.push({ page: marks[k]?.page ?? 0, nth: nth++, before: line(text.slice(from, i)).trimStart(), hit: text.slice(i, i + q.length), after: line(text.slice(i + q.length, Math.min(marks[k + 1]?.at ?? Infinity, i + q.length + 60))).trimEnd() })
  }
  return out
}
/** Where a page begins in the text, or its beginning. */
export const pageStart = (text: string, page: number): number => { const m = new RegExp(`^\\[(?:Page|Slide) ${page}\\]$`, 'm').exec(text); return m ? m.index + m[0].length : 0 }
