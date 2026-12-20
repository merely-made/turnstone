import assert from "node:assert/strict";
import "./action-form.js";

const TRANSFER = "3f6b1e28-0000-4000-8000-00000000ffee";
const SCHEMA = "graphshell.TransferAcceptIntent/v1";

const acceptAction = {
  intent: "graphshell.transfer.accept/v1",
  label: "Accept transfer",
  payload_schema: SCHEMA,
  input_form: {
    schema: SCHEMA,
    fields: [
      {
        name: "transfer_id",
        label: "Transfer",
        description: "Confirm which waiting transfer to bring onto this device.",
        required: true,
        choices: [{ value: TRANSFER, label: "2 object(s), 1 blob(s)" }],
      },
    ],
  },
};

const forms = globalThis.GraphshellActionForm;

assert.deepEqual(
  forms.composePayload(acceptAction, { transfer_id: TRANSFER }),
  { schema: SCHEMA, transfer_id: TRANSFER },
  "accepting composes a payload naming the transfer",
);

assert.throws(
  () => forms.composePayload(acceptAction, {}),
  /Choose Transfer/,
  "an unselected transfer is refused rather than sent as an empty accept",
);

assert.throws(
  () => forms.composePayload(acceptAction, { transfer_id: "some-other-transfer" }),
  /not advertised/,
  "an unadvertised transfer id is refused",
);

assert.throws(
  () => forms.composePayload(acceptAction, { transfer_id: TRANSFER, apply_now: "yes" }),
  /does not have a apply_now field/,
  "an unadvertised field is refused",
);

assert.throws(
  () =>
    forms.composePayload(
      { ...acceptAction, payload_schema: "graphshell.SomethingElse/v1" },
      { transfer_id: TRANSFER },
    ),
  /does not match the advertised payload/,
  "a form whose schema disagrees with its action is refused",
);

console.log("smoke-transfer-accept: ok");
