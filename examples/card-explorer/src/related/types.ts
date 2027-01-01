export interface RelatedCard {
  score: number;
  /** Why it is listed, as a sentence for the page. */
  reason: string;
  /** For `with`: the share of lists that play both, the usual share, and the players behind it. */
  rate?: number;
  usual?: number;
  players?: number;
}

/** A way a card is related, such as "Removes it". Higher levels are listed first. */
export interface Way {
  label: string;
  level: number;
}

export interface RelatedCards {
  cards: Map<string, RelatedCard>;
  /** For `counters` and `interacts`: what was asked about, and every way any card relates to it. */
  about?: {
    name: string;
    /** The one way that was asked for, folded. */
    way?: string;
    waysByCard: Map<string, Way[]>;
  };
}
