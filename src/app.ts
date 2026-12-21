import { mountFeedPage } from './features/feed/feed-page';

/**
 * DomainZ is a learning app: the Feed & Books experience is the whole
 * product. The code editor that used to live here was removed entirely —
 * students come to learn, not to code.
 */
export function startApp(root: HTMLElement): void {
  mountFeedPage(root);
}
