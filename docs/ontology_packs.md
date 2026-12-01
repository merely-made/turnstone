# Ontology packs and listening notes

Moved from `README.md` on 2026-11-30. The text is unchanged apart from link paths.

Turnstone's default lens selects Web Annotation, citation (CiTO), and provenance
(PROV-O). A fetched JSON or JSON-LD listening note with a recognized timed web
target adds an **Annotated passages** section to Gloss. Selecting a passage
navigates to the recording's media-fragment address. Actual playback depends
on the renderer and access to the recording.

To open a named note from a Redshank export on disk:

```sh
turnstone --open-annotation notes.json 'mere://redshank/note/voice-1'
```

To change the selection, copy [the default lens](../crates/turnstone-ontology/packs/lens.toml)
to a directory as `lens.toml`, edit its `select` list, and set
`TURNSTONE_ONTOLOGY_DIR` to that directory before launch. Additional subject
packs are TOML files alongside the lens. A local pack with the same ID replaces
the bundled version for that selection. The exported note retains its original
bytes.

When a JSON-LD, Turtle or other supported RDF document contains named relationships or types from your selected
packs, Gloss also offers **Linked records**. Browse by type, open a record,
and follow either end of a relationship within the document. **Show evidence**
reveals the original identifiers, predicate, vocabulary pack, and source URL.
A replacement or additional vocabulary takes effect on the next launch.

Open **Search saved sources** and choose **Saved linked queries…** to ask the
same question across kept HTML pages. Choose specific capture revisions, name
the query and select a record type, incoming links or outgoing links. **Create
from selected revisions** saves the definition and its source choices in the
session’s encrypted catalog. Reopen a query by name and select a statement to
read the exact retained page. The reading uses the page’s embedded JSON-LD and
shows each source and raw response revision independently.

When you keep another edition, choose it under **Sources and scope**, then
use **Use selected revisions**. A withdrawn choice appears as unavailable.
**Export definition…** and **Open definition…** exchange the portable JSON
query. To disclose evidence, first open the destination resident graph pane.
**Share to resident domain…** previews the source and statement counts and
attached session. Confirming copies the named query, source identifiers, raw
revisions and selected vocabulary statements into that session.
