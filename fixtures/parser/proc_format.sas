/* PROC FORMAT defines Format entities, and cntlin=/cntlout= are dataset
   references. A format catalog is a real dependency: a program that uses
   $SEXF. depends on whatever defined it. */

proc format library=work.formats;

   value $sexf
      "M" = "Male"
      "F" = "Female"
      other = "Unknown";

   value agegrp
      low  -< 18  = "<18"
      18   -< 65  = "18-64"
      65   - high = ">=65";

   value $trtf
      "PBO"   = "Placebo"
      "DRUGX" = "DRUGX 10 mg";

run;

proc format library=work.formats cntlin=work.format_source;
run;

proc format library=work.formats cntlout=work.format_dump;
   select $sexf agegrp;
run;
