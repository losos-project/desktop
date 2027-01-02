// The Neon Function in front of the list (docs/releases.md, "The list of
// signed releases"). Neon gives it both addresses, and no answer names them.
import index from "../../../website/release-index.js";
import { Answers } from "./answers.ts";
import { Database } from "./database.ts";

const { NEON_DATA_API_URL: api, NEON_AUTH_BASE_URL: auth } = process.env;
if (!api || !auth) throw new Error("release-list: this branch has no Data API or no Neon Auth");
const answers = new Answers(new Database(api, auth), index.CHANNELS);

export default { fetch: (request: Request) => answers.answer(request) };
