export type CollapsedGroups = Record<string, boolean>;

export function setGroupsCollapsed(
  current: CollapsedGroups,
  groupKeys: readonly string[],
  collapsed: boolean,
): CollapsedGroups {
  return { ...current, ...Object.fromEntries(groupKeys.map((key) => [key, collapsed])) };
}
