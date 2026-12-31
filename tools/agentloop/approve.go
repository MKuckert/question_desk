package main

import (
	"fmt"
	"slices"
	"time"
)

func (c client) pick(labelers []string, now time.Time) (*task, error) {
	open, err := getPages[pull](c, c.path("/pulls?state=open"))
	if err != nil {
		return nil, err
	}
	if i := slices.IndexFunc(open, func(p pull) bool { return !p.Draft }); i >= 0 {
		return nil, fmt.Errorf("%w: PR #%d is open", errNothing, open[i].Number)
	}
	all, err := getPages[issue](c, c.path("/issues?state=open&labels=%s", labelReady))
	if err != nil {
		return nil, err
	}
	for _, cand := range candidates(all) {
		picked, reason, err := c.approve(cand, labelers, now)
		if err != nil {
			return nil, err
		}
		if reason != "" {
			fmt.Fprintf(c.log, "agentloop: skip #%d: %s\n", cand.Number, reason)
			continue
		}
		return &task{Number: picked.Number, Kind: "issue", Deliver: deliverPR, Title: picked.Title, Body: picked.Body}, nil
	}
	return c.idle(labelers, now)
}

// GitHub's issue events only append, so an unchanged log means no relabel or
// rename slipped in while the issue was read; a body edit shows in its
// updated_at (docs/agents/cloud-loop.md "Approval").
func (c client) approve(cand issue, labelers []string, now time.Time) (*issue, string, error) {
	path := c.path("/issues/%d/events?", cand.Number)
	before, err := getPages[event](c, path)
	if err != nil {
		return nil, "", err
	}
	var current restIssue
	if err := c.getJSON(c.path("/issues/%d", cand.Number), &current); err != nil {
		return nil, "", err
	}
	after, err := getPages[event](c, path)
	if err != nil {
		return nil, "", err
	}
	if len(before) != len(after) {
		return nil, "issue changed while it was being checked", nil
	}
	if reason := rejectReason(after, current, labelers); reason != "" {
		return nil, reason, nil
	}
	if len(candidates([]issue{current.issue})) == 0 {
		return nil, "blocked, or got an excluded label, since it was listed", nil
	}
	if reason := notDue(current.Body, now); reason != "" {
		return nil, reason, nil
	}
	for _, b := range bodyBlockers(current.Body) {
		if b == cand.Number {
			continue
		}
		var blocker struct {
			State string `json:"state"`
		}
		if err := c.getJSON(c.path("/issues/%d", b), &blocker); err != nil {
			return nil, "", err
		}
		if blocker.State != "closed" {
			return nil, fmt.Sprintf("blocked by #%d (issue body)", b), nil
		}
	}
	cand.Title, cand.Body = current.Title, current.Body
	return &cand, "", nil
}
