// The letters that act on a list row. The focused row shows them in place of its time.
import { COMMANDS, type RowKind } from './keymap';

export function RowKeys({ kind, archivable }: { kind: RowKind; archivable?: boolean }) {
  return (
    <span className="rkeys" aria-hidden="true">
      {COMMANDS.filter((c) => c.rows?.includes(kind) && (c.id !== 'archive' || archivable)).map(
        (c) => (
          <kbd key={c.id}>{c.keys![0]![0]}</kbd>
        ),
      )}
    </span>
  );
}
