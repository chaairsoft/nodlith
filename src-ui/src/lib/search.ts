/** Shortest trimmed query that is worth sending to the backend. */
export const MIN_CONTENT_QUERY_LENGTH = 2;

/**
 * Content search reads files, so it waits for a query that can actually match
 * something instead of scanning the vault on the first keystroke.
 */
export function contentQueryReady(query: string): boolean {
  return query.trim().length >= MIN_CONTENT_QUERY_LENGTH;
}
