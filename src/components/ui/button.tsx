import { cva, type VariantProps } from "class-variance-authority";
import { forwardRef, type ButtonHTMLAttributes } from "react";
import { cn } from "@/lib/utils";

const buttonVariants = cva(
  "inline-flex items-center justify-center gap-1.5 whitespace-nowrap rounded-md font-medium transition-colors disabled:pointer-events-none disabled:opacity-40 [&_svg]:size-4 [&_svg]:shrink-0",
  {
    variants: {
      variant: {
        primary: "bg-accent text-white hover:bg-accent-strong shadow-sm shadow-accent/20",
        secondary: "bg-raised text-fg hover:bg-hover border border-border",
        ghost: "text-muted hover:text-fg hover:bg-hover",
        danger: "bg-remove/15 text-remove hover:bg-remove/25 border border-remove/30",
        success: "bg-keep/15 text-keep hover:bg-keep/25 border border-keep/30",
        outline: "border border-border-strong text-fg hover:bg-hover",
      },
      size: { sm: "h-7 px-2.5 text-xs", md: "h-8 px-3 text-[13px]", lg: "h-10 px-4 text-sm", icon: "h-8 w-8", "icon-sm": "h-7 w-7 [&_svg]:size-3.5" },
    },
    defaultVariants: { variant: "secondary", size: "md" },
  },
);

export interface ButtonProps extends ButtonHTMLAttributes<HTMLButtonElement>, VariantProps<typeof buttonVariants> {}

export const Button = forwardRef<HTMLButtonElement, ButtonProps>(({ className, variant, size, ...props }, ref) => (
  <button ref={ref} className={cn(buttonVariants({ variant, size }), className)} {...props} />
));
Button.displayName = "Button";
