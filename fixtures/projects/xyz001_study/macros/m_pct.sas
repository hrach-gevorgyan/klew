/*----------------------------------------------------------------------------
  Macro    : %pct
  Purpose  : Format a count and percentage the way the TLF shells specify.
  Params   : n=    the count
             big_n= the denominator
             out=  character variable to create
  Example  : %pct(n=nsubj, big_n=denom, out=c_npct);
  ----------------------------------------------------------------------------
  A zero count prints as 0 with no percentage, not as 0 (0.0%). The shells
  are explicit about it and a reviewer will notice.
  ----------------------------------------------------------------------------*/
%macro pct(n=, big_n=, out=);

   length &out $16;

   if &n = 0 or missing(&n) then &out = "0";
   else if missing(&big_n) or &big_n = 0 then &out = strip(put(&n, best.));
   else &out = strip(put(&n, best.)) || " (" ||
               strip(put(100 * &n / &big_n, 5.1)) || "%)";

%mend pct;
