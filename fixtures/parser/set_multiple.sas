/* set with several inputs, one carrying a dataset option, plus an indsname=
   and an end= option that are not dataset references. */

data work.ae_all;
   set sdtm.ae
       sdtm.ae_supp (in=insupp)
       archive.ae_2023 (where=(aestdtc >= "2023-01-01"))
       indsname=_source end=_last;

   length srcdom $ 20;
   srcdom = scan(_source, 2, ".");

   if _last then put "NOTE: last record read";
run;
