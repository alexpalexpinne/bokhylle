import type { BookRequest } from '../api/requests'

export const requestsChanged = 'bokhylle:requests-changed'

// Approval and acquisition can finish separately. Only a confirmed delivery
// counts as sent, even if the book is already available on the shelf.
export function decisionMessage(request: BookRequest | null): string {
  if (!request) return 'Request updated.'
  const { title, requester, deliveryStatus, phase } = request
  if (phase === 'declined') return `Declined “${title}” for ${requester}.`
  if (phase === 'ready') {
    const added = `${title} was added to ${requester}’s shelf.`
    if (deliveryStatus === 'SENT') return `${added} Sent to the reader.`
    if (deliveryStatus === 'FAILED') return `${added} Reader delivery failed. Check Delivery history in Settings.`
    return added
  }
  const approved = `Approved “${title}” for ${requester}.`
  if (phase === 'looking') return `${approved} Looking for a copy.`
  if (phase === 'getting') return `${approved} Getting a copy.`
  if (phase === 'unavailable') return `${approved} No suitable copy yet.`
  return request.status === 'approved' ? approved : 'Request updated.'
}
