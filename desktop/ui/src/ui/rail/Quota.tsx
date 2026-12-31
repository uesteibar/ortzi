// The meter at the foot of the bots. It opens the tally beside the column. The finder opens it too,
// also when there is no meter.
import { QUOTA } from '../screen';
import { RailPanel } from './RailPanel';
import { Meter, said, Tally, useQuota } from './Tally';

export function Quota() {
  const blocks = useQuota();
  return (
    <RailPanel
      title={QUOTA}
      label={said(blocks)}
      icon={blocks.length ? <Meter blocks={blocks} /> : null}
      foot
    >
      {() => <Tally blocks={blocks} />}
    </RailPanel>
  );
}
