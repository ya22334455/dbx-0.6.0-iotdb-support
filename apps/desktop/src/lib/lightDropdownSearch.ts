export function filterLightDropdownItems<T extends { label: string; title?: string }>(
  items: T[],
  query: string,
): T[] {
  const needle = query.trim().toLocaleLowerCase();
  if (!needle) return items;
  return items.filter((item) => {
    const haystack = `${item.label}\n${item.title ?? ""}\n${"section" in item ? String(item.section ?? "") : ""}`.toLocaleLowerCase();
    return haystack.includes(needle);
  });
}
