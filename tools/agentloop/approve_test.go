package main

import (
	"bytes"
	"encoding/json"
	"maps"
	"strings"
	"testing"
)

func withNoIdeas(resp map[string]string) map[string]string {
	out := map[string]string{openPath: `[]`, ideasPath: `[]`}
	maps.Copy(out, resp)
	return out
}

func TestPick(t *testing.T) {
	two := "[" + issueJSON(1, "2026-01-01T00:00:00Z", labelReady) + "," +
		issueJSON(2, "2026-02-01T00:00:00Z", labelReady) + "]"
	relabeled := "[" + strings.Trim(ownerLabeled, "[]") + "," + strings.Trim(ownerLabeled, "[]") + "]"
	body := func(text string) string { return strings.Replace(approved, "snap body", text+"\\n\\nsnap body", 1) }
	const idle = 0
	tests := []struct {
		name    string
		changes map[string]string
		seq     map[string][]string
		fail    string
		code    int
		want    int
	}{
		{name: "oldest approved", want: 1},
		{name: "open PR", changes: map[string]string{pullsPath: `[{"number":9}]`}, code: exitNothing},
		{name: "draft PR does not gate", changes: map[string]string{pullsPath: `[{"number":9,"draft":true}]`}, want: 1},
		{name: "ready PR behind a draft", changes: map[string]string{
			pullsPath: `[{"number":9,"draft":true},{"number":8,"draft":false}]`}, code: exitNothing},
		{name: "no issues", changes: map[string]string{issuesPath: `[]`}, want: idle},
		{name: "labeled by a stranger", changes: map[string]string{eventsPath(1): strangerLbl}, want: 2},
		{name: "none approved", changes: map[string]string{eventsPath(1): strangerLbl, eventsPath(2): strangerLbl}, want: idle},
		{name: "written by a stranger", changes: map[string]string{
			issuePath(1): strings.Replace(approved, `"MKuckert"`, `"mallory"`, 1)}, want: 2},
		{name: "commented on later", changes: map[string]string{
			issuePath(1): strings.Replace(approved, "2026-03-01T", "2026-03-02T", 1)}, want: 2},
		{name: "blocker in the body", changes: map[string]string{
			issuePath(1): body("Blocked by: #5"), issuePath(5): `{"state":"open"}`}, want: 2},
		{name: "closed blocker in the body", changes: map[string]string{
			issuePath(1): body("Blocked by: #5"), issuePath(5): `{"state":"closed"}`}, want: 1},
		{name: "excluded label since the listing", changes: map[string]string{
			issuePath(1): strings.Replace(approved, `"labels":[`, `"labels":[{"name":"needs-info"},`, 1)}, want: 2},
		{name: "blocked since the listing", changes: map[string]string{
			issuePath(1): strings.Replace(approved, `"blocked_by":0`, `"blocked_by":1`, 1)}, want: 2},
		{name: "unknown blockers since the listing", changes: map[string]string{
			issuePath(1): strings.Replace(approved, `"issue_dependencies_summary"`, `"other"`, 1)}, want: 2},
		{name: "not due yet", changes: map[string]string{issuePath(1): body("Due: 9999-01-01")}, want: 2},
		{name: "changed while being read", seq: map[string][]string{eventsPath(1): {ownerLabeled, relabeled}}, want: 2},
		{name: "empty answer", changes: map[string]string{issuePath(1): `{}`}, want: 2},
		{name: "garbage JSON fails closed", changes: map[string]string{pullsPath: `nope`}, code: exitError},
		{name: "PR error fails closed", fail: pullsPath, code: exitError},
		{name: "events error fails closed", fail: eventsPath(1), code: exitError},
		{name: "issue error fails closed", fail: issuePath(1), code: exitError},
		{name: "blocker error fails closed", changes: map[string]string{issuePath(1): body("Blocked by: #5")},
			fail: issuePath(5), code: exitError},
	}
	for _, tt := range tests {
		t.Run(tt.name, func(t *testing.T) {
			resp := withNoIdeas(map[string]string{
				pullsPath: `[]`, issuesPath: two,
				eventsPath(1): ownerLabeled, issuePath(1): approved,
				eventsPath(2): ownerLabeled, issuePath(2): approved,
			})
			maps.Copy(resp, tt.changes)
			f := &fakeGH{resp: resp, seq: tt.seq, fail: map[string]bool{tt.fail: true}}
			var out, errb bytes.Buffer
			code := run([]string{"pick", "--repo", "MKuckert/question_desk", "--labelers", "MKuckert"}, f.gh, &out, &errb)
			if code != tt.code {
				t.Fatalf("exit %d, want %d; stderr: %s", code, tt.code, errb.String())
			}
			if tt.code != 0 {
				if out.Len() != 0 {
					t.Errorf("stdout not empty: %q", out.String())
				}
				return
			}
			var got task
			if err := json.Unmarshal(out.Bytes(), &got); err != nil {
				t.Fatal(err)
			}
			if got.Number != tt.want || (got.Kind == "issue") != (tt.want != idle) ||
				strings.Contains(out.String(), "snap") != (tt.want != idle) {
				t.Errorf("picked %+v, want #%d", got, tt.want)
			}
		})
	}
}

func TestPickPaginates(t *testing.T) {
	var page1 []string
	for n := 1; n <= perPage; n++ {
		page1 = append(page1, issueJSON(n, "2026-06-01T00:00:00Z", labelReady, "needs-info"))
	}
	page2 := strings.TrimSuffix(issuesPath, "1") + "2"
	f := &fakeGH{resp: map[string]string{
		pullsPath: `[]`, issuesPath: "[" + strings.Join(page1, ",") + "]",
		page2:           "[" + issueJSON(500, "2026-01-01T00:00:00Z", labelReady) + "]",
		eventsPath(500): ownerLabeled, issuePath(500): approved,
	}}
	var out, errb bytes.Buffer
	if code := run([]string{"pick", "--repo", "MKuckert/question_desk", "--labelers", "MKuckert"}, f.gh, &out, &errb); code != 0 {
		t.Fatalf("exit %d: %s", code, errb.String())
	}
	if !strings.Contains(out.String(), `"number":500`) {
		t.Errorf("got %s", out.String())
	}
}
