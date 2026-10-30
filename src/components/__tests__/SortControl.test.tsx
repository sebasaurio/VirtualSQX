import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { SortControl, SORT_LABELS } from "../SortControl";
import type { SortKey } from "../../types";

const renderControl = (
  props: Partial<React.ComponentProps<typeof SortControl>> = {},
) =>
  render(
    <SortControl
      sortBy={props.sortBy || "name"}
      sortDir={props.sortDir || "asc"}
      onChange={props.onChange || vi.fn()}
      {...props}
    />,
  );

describe("SortControl", () => {
  it("renders correctly with default props", () => {
    renderControl();

    const select = screen.getByTitle("Ordenar por");
    expect(select).toBeInTheDocument();
    expect(select).toHaveValue("name");

    (Object.keys(SORT_LABELS) as SortKey[]).forEach((key) => {
      expect(screen.getByText(SORT_LABELS[key])).toBeInTheDocument();
    });

    expect(screen.getByTitle("Ascendente")).toBeInTheDocument();
  });

  it("calls onChange with correct value when changing sort key", async () => {
    const user = userEvent.setup();
    const onChange = vi.fn();
    renderControl({ sortBy: "name", sortDir: "asc", onChange });

    const select = screen.getByTitle("Ordenar por");
    await user.selectOptions(select, "status");

    expect(onChange).toHaveBeenCalledWith("status", "asc");
  });

  it("calls onChange with toggled direction when clicking the direction button", async () => {
    const user = userEvent.setup();
    const onChange = vi.fn();
    renderControl({ sortBy: "name", sortDir: "asc", onChange });

    const button = screen.getByTitle("Ascendente");
    await user.click(button);

    expect(onChange).toHaveBeenCalledWith("name", "desc");
  });

  it("shows the correct title and toggles from desc to asc", async () => {
    const user = userEvent.setup();
    const onChange = vi.fn();
    renderControl({ sortBy: "symbol", sortDir: "desc", onChange });

    const button = screen.getByTitle("Descendente");
    expect(button).toBeInTheDocument();
    await user.click(button);

    expect(onChange).toHaveBeenCalledWith("symbol", "asc");
  });

  it("does not render the wide-narrow icon when sortBy is not file_size", () => {
    const { container } = renderControl({ sortBy: "name", sortDir: "asc" });
    expect(container.querySelector(".lucide-arrow-down-wide-narrow")).not.toBeInTheDocument();
  });

  it("renders the wide-narrow icon when sortBy is file_size", () => {
    const { container } = renderControl({ sortBy: "file_size", sortDir: "asc" });
    expect(container.querySelector(".lucide-arrow-down-wide-narrow")).toBeInTheDocument();
  });
});
