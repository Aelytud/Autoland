/** "Good evening" for the hour of the day. */
export const dayPart = (hour: number): string => (hour < 5 ? 'Good night' : hour < 12 ? 'Good morning' : hour < 18 ? 'Good afternoon' : 'Good evening');

/** The greeting, or a text of one's own with `{greeting}` and `{name}` filled in. */
export function greet(now: Date, person: string, text = ''): string {
  const part = dayPart(now.getHours());
  if (text.trim()) return text.replaceAll('{greeting}', part).replaceAll('{name}', person).trim();
  return person ? `${part}, ${person}` : part;
}
