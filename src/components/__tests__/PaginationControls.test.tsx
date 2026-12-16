import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { PaginationControls } from "../PaginationControls";

describe("PaginationControls", () => {
  it("does not render when total is 100 or less", () => {
    const { container } = render(
      <PaginationControls
        from={1}
        to={10}
        total={100}
        page={0}
        pages={10}
        onPageChange={() => {}}
      />
    );
    expect(container).toBeEmptyDOMElement();
  });

  it("renders correctly with valid props", () => {
    render(
      <PaginationControls
        from={1}
        to={10}
        total={150}
        page={0}
        pages={15}
        onPageChange={() => {}}
      />
    );
    expect(screen.getByText("Mostrando 1–10 de 150")).toBeInTheDocument();
    expect(screen.getByText("1 / 15")).toBeInTheDocument();
  });

  it("disables the previous button on the first page", () => {
    render(
      <PaginationControls
        from={1}
        to={10}
        total={150}
        page={0}
        pages={15}
        onPageChange={() => {}}
      />
    );
    const prevButton = screen.getByRole("button", { name: /Anterior/i });
    const nextButton = screen.getByRole("button", { name: /Siguiente/i });

    expect(prevButton).toBeDisabled();
    expect(nextButton).toBeEnabled();
  });

  it("disables the next button on the last page", () => {
    render(
      <PaginationControls
        from={141}
        to={150}
        total={150}
        page={14}
        pages={15}
        onPageChange={() => {}}
      />
    );
    const prevButton = screen.getByRole("button", { name: /Anterior/i });
    const nextButton = screen.getByRole("button", { name: /Siguiente/i });

    expect(prevButton).toBeEnabled();
    expect(nextButton).toBeDisabled();
  });

  it("calls onPageChange with correct values when buttons are clicked", async () => {
    const user = userEvent.setup();
    const onPageChange = vi.fn();

    render(
      <PaginationControls
        from={11}
        to={20}
        total={150}
        page={1}
        pages={15}
        onPageChange={onPageChange}
      />
    );

    const prevButton = screen.getByRole("button", { name: /Anterior/i });
    const nextButton = screen.getByRole("button", { name: /Siguiente/i });

    await user.click(prevButton);
    expect(onPageChange).toHaveBeenCalledWith(0);

    await user.click(nextButton);
    expect(onPageChange).toHaveBeenCalledWith(2);
  });
});
