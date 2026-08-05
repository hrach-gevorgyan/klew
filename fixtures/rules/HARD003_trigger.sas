/* HARD003 — a subject written into the code. Somebody found this patient's
   lab value wrong the week before a data cut, patched it here, and the patch
   shipped. It applies to every run after it, whatever the raw data says by
   then, and nothing in the output shows that one row was treated differently
   from the rest. */
data adam.adlb;
   set sdtm.lb;

   if usubjid = "ABC-001-045" and paramcd = "ALT" then aval = 42;

   /* And the list form, which is the same thing after the second exception. */
   if usubjid in ("ABC-002-011", "ABC-002-014") then dtypfl = "Y";
run;
