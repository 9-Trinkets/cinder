import * as api from '../api'
import CardMovie from './CardMovie'

/** A movie is a card in the pack's look that covers the transcript. */
export default function MovieModal(props: {
  movie: api.MovieData
  frame: number
  onAdvance: () => void
  onClose: () => void
  /** Cover only the area it sits in (the transcript), not the screen. */
  contained?: boolean
}) {
  return <CardMovie {...props} />
}
