export function buildCoverUrl(
  coverBaseUrl: string,
  itemId: string,
  hasCover = true,
  width = 400
): string | null {
  if (!hasCover || !coverBaseUrl || !itemId) {
    return null;
  }
  return `${coverBaseUrl}/${encodeURIComponent(itemId)}?width=${width}`;
}

export function buildAuthorImageUrl(
  authorImageBaseUrl: string,
  authorId: string,
  hasImage = true
): string | null {
  if (!hasImage || !authorImageBaseUrl || !authorId) {
    return null;
  }
  return `${authorImageBaseUrl}/${encodeURIComponent(authorId)}`;
}
