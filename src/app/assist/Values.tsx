// What a stored value was and became.
import { fieldRows } from "./text";

export function Values({
  before,
  after,
  names = ["Before", "After"],
}: {
  before: string | null;
  after: string | null;
  names?: [string, string];
}) {
  const rows = fieldRows(before, after);
  if (rows === null)
    return (
      <div className="versions">
        {[before, after].map((text, i) => (
          <div key={names[i]}>
            <p className="value-name">{names[i]}</p>
            <pre tabIndex={0}>{text || "Empty"}</pre>
          </div>
        ))}
      </div>
    );
  if (rows.length === 0) return <p className="secondary note">No values are kept for this change.</p>;
  return (
    <table className="values">
      <thead>
        <tr>
          <th scope="col">
            <span className="sr-only">Field</span>
          </th>
          <th scope="col">{names[0]}</th>
          <th scope="col">{names[1]}</th>
        </tr>
      </thead>
      <tbody>
        {rows.map((row) => (
          <tr key={row.field}>
            <th scope="row">{row.field}</th>
            <td>{row.before}</td>
            <td>{row.after}</td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}
