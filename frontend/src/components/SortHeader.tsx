type Props = {
  label: string
  active: boolean
  descending: boolean
  onSort: () => void
  className?: string
}

/** A list column heading that sorts, as in a Finder list view. */
export default function SortHeader({ label, active, descending, onSort, className }: Props) {
  return (
    <th className={className} aria-sort={active ? (descending ? 'descending' : 'ascending') : 'none'} data-sorted={active ? 'true' : undefined}>
      <button type="button" className="th-sort" data-ui-sound="click" onClick={onSort}>
        <span>{label}</span>
        <span className="th-sort-arrow" aria-hidden="true" />
      </button>
    </th>
  )
}
