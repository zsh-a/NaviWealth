const ADDRESS_LIMIT = 140;

type SearchLead = {
  title: string;
  snippet: string;
  address: string;
  addressTruncated: boolean;
};
export type SearchDisplay = {
  query: string;
  results: SearchLead[];
  truncated: boolean;
};

/** Retain a bounded display snapshot, not the full provider response. */
export function display(value: NaviExtension.PublicSearchResult): SearchDisplay {
  return {
    query: value.query,
    results: value.results.map(({ title, snippet, url }) => {
      const address = [...url];
      return {
        title,
        snippet,
        address: address.slice(0, ADDRESS_LIMIT).join(""),
        addressTruncated: address.length > ADDRESS_LIMIT,
      };
    }),
    truncated: value.truncated,
  };
}

function lead(value: NaviExtension.Json): SearchLead | null {
  if (value === null || typeof value !== "object" || Array.isArray(value)) {
    return null;
  }
  const { title, snippet, address, addressTruncated } = value;
  if (
    typeof title !== "string" ||
    typeof snippet !== "string" ||
    typeof address !== "string" ||
    typeof addressTruncated !== "boolean"
  ) {
    return null;
  }
  return { title, snippet, address, addressTruncated };
}

export function readDisplay(value: NaviExtension.Json | undefined): SearchDisplay | null {
  if (value === null || typeof value !== "object" || Array.isArray(value)) {
    return null;
  }
  const { query, results, truncated } = value;
  if (typeof query !== "string" || !Array.isArray(results) || typeof truncated !== "boolean") {
    return null;
  }
  const leads: SearchLead[] = [];
  for (const item of results) {
    const parsed = lead(item);
    if (!parsed) {
      return null;
    }
    leads.push(parsed);
  }
  return { query, results: leads, truncated };
}
